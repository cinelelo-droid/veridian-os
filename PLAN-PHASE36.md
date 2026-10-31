# PLAN-PHASE36 — the interrupt-door completion phase: `SYS_VCPU_KICK` (A-36-1, row 76) lands the async vcpu channel R0_8 §7.1 item-4 calls absent; MSI/MSI-X authoring (A-36-2, row 77) turns the pt profile's excised caps into per-vector Interrupt caps bound through the IR table; INTx trigger/polarity authored from MADT (A-36-3); the claim-span contract closes the P33-R4 drift class first (adopted roadmap, reconciled to the merged tree)

**Base:** `hoplite/parion-f1e092d0` @ `fc2fa63` (Phase-35 closure —
the live-binding lifecycle milestone landed SOUND at 35-rev
`fc6fd7a`: `ptvblk` under `intremap=1` 3/3 —
`[P35-PROBE] observed=true` → `[P35-DRAIN] bdf=0000:00:03.0
disarmed=true revoked=1 probe=true` → `attach=Ok` →
`[P35-QUIESCE] did=2 cleared=1` → `quiesce=Ok` → `detach=Ok` →
gen-2 re-attach + settle quiesce; review 0c/0M/3m/3n — m-35-1..3
carried as disposition candidates, n-35-1..3 recorded). Host suite
at the 35-rev base: **2218/0/19 + 19 doctests** (the count never
decreases).

**Track:** R0.8 Track-E — the ninth phase of
`PLAN-ROADMAP-PHASES-28-42.md` (row 36; the file is absent at HEAD
by construction — read verbatim from origin `487ce77`). TCG-first
with every guest-observing leg K-parked run-ready
(`kernel/logs/r36-k/NOTES.md`, self-labeled "not evidence"); the box
has no KVM and QEMU 6.2 TCG lacks `nrip-save`/`invtsc`
(MissingInvariantTsc — BSP-only Vm runs, no `-smp` storm evidence;
`kernel/logs/solo-integration/storm-tcg-attempts.cmd.txt`).

**Why now:** the lifecycle half of passthrough is landed end-to-end —
claim → attach (`Ok` under IR) → live quiesce → drained detach →
re-provision — and the remaining seam between a claimed endpoint and
the domain that owns it is exactly the interrupt surface. The
roadmap's Phase-36 text names it verbatim: A-36-1 `SYS_VCPU_KICK`
(cross-CPU IPI to the resident vcpu's CPU, or a flag checked at the
next exit if the vcpu is not resident — the async channel R0_8 §7.1
item-4: "no async channel and no exit deadline exist"); A-36-2 (a
`SYS_INTERRUPT_*` extension mapping a claimed device's MSI-X table
entries to Interrupt caps one-per-vector, kernel-authored message
addr/data through the IR table where IR is armed, fail-closed
refusal where IR is absent); A-36-3 (INTx trigger/polarity/
destination authored from ACPI _PRT/MADT overrides). AD-3 §3 names
the same scope. Three standing debts were scoped and weighed for
the milestone decision — the G4 claim-span class, the m-35-1..3
minors, and the reclaim-thread deferred-evidence carry — see the
rulings and DQs; none outranks the interrupt milestone.

**The kick is a flag plus an IPI, never a preemption claim.**
`SYS_VCPU_KICK(vcpu_cptr)` per A-36-1: `VcpuRunState::Parked` →
`kick_pending` latched, consumed at the next exit (or next entry)
→ the run returns the new `VmExit::Kick` →
`VCPU_RUN_EXIT_KICK` (class 16, additive after 1–15 —
`shared/src/syscall_abi.rs:435-449`). `VcpuRunState::Entered{cpu}`
→ latch + `send_ipi_to_logical(cpu, …)` over the existing R0_10
IPI machinery (`kernel/src/arch/x86_64/smp.rs:2324-2365` — vectors
250/251/252 taken by yield/TLB-shootdown/pull-task; the kick vector
is a new allocation the amendment names). On SVM the armed INTR
intercept (DQ-29-8: `svm_vcpu_run` arms `set_intr_intercepts` every
entry) forces the in-flight `vmrun` out → the exit fold sees the
flag → `Kick`, not `ExternalInterrupt`. The ModelOnly arm is the T
leg: `pause_pending → Pause else Halt` gains the `kick_pending` arm
→ `Kick` — the door semantics proven on TCG verbatim. The
resident-IPI-forces-exit leg is K-parked (no real `vmrun` on this
box) and recorded run-ready — never claimed.

**A-36-2 authors through the IR table or refuses by name.** The
kernel half is three legs: (i) the mint — a lazy per-vector
`Interrupt` singleton minted door-side by the new row (row 77,
naming per the A-36-2 text: device handle + table index +
notification + badge + destination slot; the claim-authority check
rides the minted handle's CDT liveness the way `SYS_DEVICE_CFG`'s
owner gate does). Claim-time mint is rejected on its face — an
MSI-X table can carry 2048 vectors and `MAX_CLAIM_WINDOW`=76 stands
(`cap/space.rs:999-1003`); per-vector caps never enter claim
windows. (ii) The IRTE payload — `program_device_irte`'s parked
`(IRTE_ATTACH_VECTOR=0xFD, DEST=0)` (`intel_ir.rs:56-59`, DQ-25-8)
becomes an authored `(vector, dest)` on the allocated index, IEC
index-selective invalidation verbatim, `GateIrteLease` provenance
(M-34-1) carried. Where no IR table is armed (`intremap=0`, no
unit, `ECAP.IR=0`) the door refuses by name — never a compat-format
MSI: GCMD.CFI stands clear, so a guest's raw `0xFEE…`-address write
faults at the IOMMU instead of delivering — the fail-closed
hardware posture is the fallback, not a software hope. (iii) The
delivery dispatch — the authored vector must reach the bound
notification: a reserved IDT band above the IOAPIC ceiling
(`IRQ_BASE`+`MAX_IRQ_LINE` ≈ 151 — `ioapic.rs:30`, the bind door's
`IRQ_BASE + irq` vector rule at `syscall/mod.rs:2857-2880`) and
below the IPI cluster (250–252), whose entries route vector→binding
→ `signal_and_consume` (`trigger_hardware_interrupt`'s shape,
`syscall/mod.rs:5905`). `SYS_IRQ_ACK` on an MSI cap has no IOAPIC
line to unmask — the amendment names the ack semantics (re-arm of
the vector's binding slot; the singleton rule carried). IRTE index
allocation under the direct-mapped convention (index = source-id,
`IR_TABLE_MAX_SID`=2047): a claimed device's sid slot serves
single-vector MSI; multi-vector MSI-X needs indices the sid slot
cannot supply — a kernel-owned allocation band is DQ-36-4.

**The claim-span contract lands before the mint surface grows.**
The P33-R4 per-page mint has struck three times: 33.4's e1000
window `40..110` swallowing spec slots `48..55` and vblk `64..70`
swallowing `67/68`+`DOMAIN_DMA_EVIDENCE_SLOT 69` (each repaired
in-step), and the vfs real span `600..642` vs declared `600..639`
(commits `21ff5f8`/`d47d762`, review G4). The loader's preflight
(`init/src/loader.rs` ~1755-1791) checks window-vs-window overlap
only — never window-vs-spec-slot. A-36-2's lazy mints grow the
*door-side* surface, not windows — but this phase touches the mint
machinery again, and the contract fix (a declared claim-span bound
the resolve-time preflight enforces against every declared
non-claim slot) is a precondition for that, not a cleanup nicety.
Recommended: lands as 36.2 (DQ-36-6).

**INTx authoring is already half-present.** MADT ISO records parse
today (`acpi/madt.rs:114` — `InterruptOverride{bus,irq,gsi,
polarity,trigger_mode}`, `decode_interrupt_flags`, `MAX_MADT_
OVERRIDES`=32); `author_endpoint_irqs` (`platform/iommu_wiring.rs`)
verdicts `Authored{line}` from cfg 0x3D/0x3C and the bind door
programs `configure_irq(irq, vector, dest=0, masked)` with no
trigger/polarity surface. A-36-3 consumes the ISOs: the verdict
journal gains `Authored{gsi,trigger,polarity}`; `configure_irq`
honors the authored config (PCI INTx level/low vs ISA edge/high);
the ioapic model consumes the authored trigger semantics — n-32-1's
masked-edge/vector-match conventions become authored-behavior legs.
Under TCG q35 the authored values are recorded verbatim whatever
the firmware declares.

**What Phase 36 produces:**
1. `SYS_VCPU_KICK` (row 76, A-36-1): the vcpu kick door — flag at
   the next exit for a non-resident vcpu, cross-CPU IPI for a
   resident one — the async signal seam R0_8 §7.1 item-4 names,
   landed kernel-side; `VmExit::Kick` + `VCPU_RUN_EXIT_KICK`=16;
   ModelOnly consume-at-entry is the T leg; the resident-IPI leg
   K-parked run-ready.
2. The claim-span contract (36.2): spec-declared claim windows can
   never again swallow declared slots — the loader's resolve-time
   preflight enforces window-vs-spec-slot disjointness, and the
   allocation places windows in declared territory.
3. A-36-2 kernel side (row 77, naming per the amendment): lazy
   per-vector `Interrupt` mint door-side; IRTE payload authored
   (real vector/dest, not the parked `0xFD`); a reserved IDT vector
   band dispatching to bound notifications; the refusal matrix
   proven (IR absent → refused by name; index band exhausted →
   refused; unclaimed/unowned device → refused; cap absent →
   refused).
4. The vmm MSI/MSI-X passthrough (36.4): the pt shadow's excision
   lifts — the guest sees real MSI/MSI-X caps (DQ-33-4 closes by
   the same amendment); the guest-facing MSI-X table policy
   (authored-write vs shadow page); per-vector bind → notify →
   inject choreography on the model.
5. A-36-3 INTx authoring (36.5): `Authored{gsi,trigger,polarity}`
   verdicts from MADT ISOs; the authored config reaching the RTE;
   ioapic trigger-semantics legs.
6. Dispositions + hygiene (36.6): m-35-1..3 landed; n-35-1..3
   recorded.
7. `kernel/logs/r36-k/NOTES.md` + the amendment ratification +
   doc tails (36.7) — every parked leg carried verbatim plus the
   roadmap's own Phase-36 guest legs recorded run-ready as 36-K1.

Rulings marked **PROPOSED** await architect ratification — see the
Sign-off block.

## Normative inputs (binding)

- `docs/ring0/R0_8_DRIVER_DOMAINS.md` — §5 (the singleton bind rule
  — `SYS_INTERRUPT_BIND` resolves one line; a range cap fails
  closed — carried verbatim into per-vector MSI caps), §7.1 item-4
  ("no async channel and no exit deadline exist — an irqfd-like
  door would be an amendment" — A-36-1 is that amendment), §11
  (carried deferrals this phase discharges or re-affirms).
- `docs/ring0/R0_6_IOMMU_DESIGN.md` — §5.3 ("the VMM must ensure
  the device's MSI address is an IR-indexed address, not a raw
  host physical/bus address" — the authoring rule A-36-2
  implements), §5.4 (the IR enablement sequence — Option 2
  untranslated-MSI rejected for passthrough verbatim).
- `docs/ring0/R0_10_*.md` — the cross-CPU IPI set (250 yield, 251
  TLB shootdown, 252 pull-task) and its lock-order contract — the
  kick IPI rides this machinery; the vector allocation is the
  amendment's.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — rows 32/36 singleton
  text, row 70 claim-install semantics, the rows-71–79 allocation
  table (the delegated append convention from 30.6: rows append
  ALLOCATED with the phase's amendments named — 76/77 this phase).
- `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` — §3 (the
  Phase-36 gains named verbatim: `VCPU_KICK` + MSI/MSI-X caps +
  INTx trigger/polarity), R-LDD-8/9 (H/T/K/HW honesty; parked legs
  recorded pending, never absent).
- The roadmap's Phase-36 text verbatim
  (`PLAN-ROADMAP-PHASES-28-42.md` @ `487ce77`, rows 419–456 —
  file absent at HEAD): A-36-1..3 as above; steps 36.1 kick
  kernel+vmm (H+T+K), 36.2 MSI kernel side + T refusal
  (H+T(refusal)), 36.3 vmm MSI-X passthrough (H+K), 36.4 A-36-3
  ACPI authoring + verdict journal `Authored{gsi,trigger,polarity}`
  (H+T), 36.5 amendment ratification (doc); exit = A-36-1 live on
  K, A-36-2/3 code + refusal on T, real-silicon MSI delivery → 37.
  This plan reorders to land the claim-span contract before the
  mint surface grows and folds the doc sweep into 36.7.
- `shared/src/syscall_abi.rs` — rows 71–79 verified against the
  merged tree (76 `SYS_VCPU_KICK` named-reserved for A-36-1; 77–79
  reserved — 77 proposed for the A-36-2 verb, 78–79 stay
  untouched); `VCPU_RUN_EXIT_*` classes 1–15 (`:435-449`) →
  `KICK`=16 additive; `SYS_INTERRUPT_BIND`=32 / `SYS_IRQ_ACK`=36 /
  `CAP_TYPE_INTERRUPT`=9.
- `kernel/src/vm.rs` — `VcpuRunState::{Parked,Entered{cpu,runner}}`
  latch (:1236-1409); `pause_pending`/`pause()` precedent
  (SYS_VCPU_PAUSE, cooperative — the consume-at-entry shape the
  kick flag mirrors); `VmExit::encode` (:409-450 — the class table
  `KICK` extends); `svm_vcpu_run` (:1891-2007 — NRIPS/NP gates,
  `set_intr_intercepts` armed every entry per DQ-29-8, the
  `lapic_exit_vector` read — the resident-kick consume point).
- `kernel/src/syscall/mod.rs` — the `SYS_VCPU_RUN`/`PAUSE` door
  shape (:4955-5012 — `enter_vcpu_run` → CAP_SPACE prep → run
  outside CAP_SPACE); `SYS_INTERRUPT_BIND` (:2790-2900 — reap-then-
  insert under one CAP_SPACE hold, `BOUND_INTERRUPTS[16]`,
  `configure_irq(irq, IRQ_BASE+irq, dest=0, masked)`); `SYS_IRQ_ACK`
  (:4100-4161 — singleton rule, `irq_ack_allowed`, `MAX_IRQ_LINE`
  bound); `trigger_hardware_interrupt` (:5905 — registry →
  `signal_and_consume` → `unblock_thread`; dead-notification evict +
  mask reclaim).
- `kernel/src/iommu/` — `intel_ir.rs:56-59` (`IRTE_ATTACH_VECTOR`
  0xFD/`DEST` 0 — the parked payload DQ-25-8 names); `intel_
  encoding.rs` ~860-980 (`encode_irte_fixed`,
  `encode_remappable_msi_address(index, sub_valid)` —
  `VTD_MSI_HEAD=0xFEE<<20`, `VTD_IR_MSI_DATA=0`); `intel_vtd.rs`
  ~1164-1264 (`program_device_irte`/`unprogram_device_irte` —
  note_sid before volatile writes, IEC index-selective
  invalidation); `mod.rs` ~1887-1971 (`GateIrteLease` M-34-1,
  `attach_gate_program_irte`, `unprogram_irte_for_attach`),
  `nonzero_fault_snapshot` :1490-1505 (m-35-1), the
  `drain_held_binding` lattice; `platform/interrupt.rs` —
  `InterruptSource::{LegacyIsaLine,PciMsi{bdf,message},
  PciMsiX{bdf,table_entry}}` (the variant surface exists —
  policy-only, no MSI payload programming today).
- `kernel/src/platform/iommu_wiring.rs` — `author_endpoint_irqs`
  (~195-335: `EndpointIrqProbe{pin,line}`, verdicts
  Authored/AlreadyDeclared/Unprobed/PinAbsent/LineAbsent/
  Unbindable/IsaCollision/SourceCapacity/RecordAbsent — the
  journal `Authored{gsi,trigger,polarity}` extends).
- `kernel/src/acpi/madt.rs` — `InterruptOverride` decode (:114,
  `decode_interrupt_flags` :247-255, `MAX_MADT_OVERRIDES`=32) — the
  A-36-3 authoring substrate already in tree.
- `kernel/src/cap/space.rs` — the claim mint (:2740-2800 —
  `ClaimSlot::Interrupt{line}` per declared ISA source only;
  "MSI/MSI-X sources deliver no cap until a contract amendment
  names the path" — A-36-2 is that path);
  `MAX_CLAIM_IOMEM_PAGES`=72/`MAX_CLAIM_WINDOW`=76 (:999-1003);
  `interrupt_singleton_line` (`cap/capability.rs:504` — the
  `(end<<16)|start` line encoding per-vector caps reuse).
- `vmm_smoke/src/pt/` — `cfgshadow.rs` (`CAP_ID_MSI=0x05`/
  `CAP_ID_MSIX=0x11`, `MSIX_CAP_LEN`=12, `msi_cap_len(ctrl)`,
  `excised_dwords`, `DropClass::Excised`=7, `msix_cap()` accessor —
  the DQ-33-4 excision A-36-2 lifts); `ioapic.rs` (the INTx chain —
  `Interrupt` singleton → `INTERRUPT_BIND` → notify → RTE decode →
  `VM_INJECT_INTERRUPT` → EOI → `IRQ_ACK`; `NotifyOutcome`/
  `EoiOutcome`); `mod.rs` (`PtDoor` — `interrupt_bind`/`irq_ack`/
  `vm_inject` surface the MSI leg extends); `barmirror.rs` (the
  BAR-window span proof the MSI-X table page policy composes);
  `pt_leg.rs` (:163-168 curated-BAR rationale — the MSI-X window
  BAR reads unassigned today — and the `msix=` evidence print).
- `init/src/loader.rs` — claim spec requests + `base_slot`
  placement (~1102, ~1274-1399: e1000 base 40, vblk base 120,
  VMM_SYNC 112/113) and the resolve/preflight surface
  (~1740-1791 — window-vs-window only); the DOMAIN_SERVICE band
  96–102 (`shared/src/slot_layout.rs:88-115`) — the spec slots the
  grown windows swallowed.
- `kernel/logs/r35-k/NOTES.md` — every carried leg verbatim (K-1..
  K-5, 31-K1..K6, 32-K1..K5, 33-K1..K3, 34-K1, 35-K1), the K-leg
  conventions (n-32-1 IOAPIC eoi/masked-edge semantics — the
  authoring surface A-36-3 reaches), the R0_8 §7.1 async-channel
  gap the kick closes.
- `REVIEW-INTERNAL-PHASE35-2026-09-21.md` — m-35-1..3 (the
  dispositions 36.6 lands: requester-scoped probe verdict;
  `disarm_queue_for_bdf` skipping active-unarmed stamped entries;
  the claimed-but-absent door-side closing drain pass), n-35-1..3
  (recorded).
- `tools/run-r35-pt-tcg.sh` — the runner shape (grid N×
  `intremap`{0,1} × {`pt`,`ptvblk`}, marker-chain checker,
  serial-interleave retry) the r36 runners copy.

## Provisional-row allocation (verified against the merged tree)

| Row | Name | Amendment | Phase | Status |
|---|---|---|---|---|
| 71 | `SYS_VCPU_REGS` | A-29-1 | 29 | ALLOCATED |
| 72 | `SYS_VCPU_SREGS` | A-30-1 | — | named-reserved; parked (DQ-31-3) — trigger still unmet (no K box) |
| 73 | `SYS_GMEM_MAP_RANGE` | A-30-2 | 30 | ALLOCATED |
| 74 | `SYS_GMEM_MAP_IOMEM` | A-32-1 | 32 | ALLOCATED |
| 75 | `SYS_DEVICE_CFG` | A-32-4 | 32 | ALLOCATED |
| 76 | `SYS_VCPU_KICK` | A-36-1 | 36 | **allocated by this plan** (row 76 named-reserved for it verbatim) |
| 77 | `SYS_INTERRUPT_MSI_BIND` (name per A-36-2 text) | A-36-2 | 36 | **allocated by this plan** — the `SYS_INTERRUPT_*` extension; lazy per-vector mint |
| 78–79 | reserved | — | — | never allocate without an amendment |

**Two ABI rows consumed — both by the amendments the roadmap
already names.** Row 76 was named-reserved for A-36-1; row 77 is
the first free row for the A-36-2 verb (the roadmap calls it a
"`SYS_INTERRUPT_*` extension"; the recommended shape is a new
mint-and-bind verb rather than an arg-stretch of row 32 — DQ-36-3).
`VCPU_RUN_EXIT_KICK`=16 extends the exit-class table (additive, not
a row). No reserved DMA row (67–69) is touched.

## Rulings

| ID | Ruling (PROPOSED — architect ratifies) |
|---|---|
| P36-R1 | Enter on the Phase-35 closure base `fc2fa63` or later. P27-R1..R3/P28-R3/P29-R1/P30-R1..R3/P31-R1..R10/P32-R1..R11/P33-R1..R7/P34-R1..R5/P35-R1..R5 carry verbatim: contracts normative; contract files additive-only; no hardware claims; TCG proves the emulated path only; `docs/ring0/` normative text is not edited (status tails + the delegated ABI append excepted). The K-park doctrine carries — every guest-observation leg is recorded run-ready in `kernel/logs/r36-k/NOTES.md`, self-labeled "not evidence"; the phase never holds open waiting on the box. |
| P36-R2 | **The kick never claims a deadline it cannot prove.** `SYS_VCPU_KICK` latches `kick_pending` and (resident case) sends the IPI — the door returns on the latch+IPI, not on the exit; the contract promises "the vcpu's current or next run observes the kick", never a bounded latency. Non-resident: the flag sits until the next exit/entry consumes it — coalesced, a second kick on a latched flag is a no-op `Ok`. Refusals are typed: wrong cap type / dead cap / a vcpu outside the caller's claim authority — the same owner-gate shape `SYS_VCPU_PAUSE` carries. |
| P36-R3 | **MSI authoring is fail-closed through IR or absent.** A-36-2 never authors a compat-format message: where no IR table is armed the new door refuses by name, and a guest-written raw `0xFEE…` address faults at the IOMMU (GCMD.CFI stands clear) — the refusal is hardware-shaped before it is software-shaped. The authored payload replaces the parked `0xFD` only on IRTE indices this phase's allocation owns; the attach-time sid-indexed parked entry is untouched by it. |
| P36-R4 | **The claim-span contract: a spec's declared slots are inviolable.** The loader's resolve-time preflight checks every computed claim window against every declared non-claim slot (sync pair, anchors handled init-side, DOMAIN_SERVICE band, stage/grant/evidence slots) — window-vs-window alone is the proven-insufficient surface (three recorded strikes: 33.4 e1000/vblk, vfs `600..642`). Per-vector MSI caps mint door-side, never into windows — the fix constrains placement, not cap count. |
| P36-R5 | Lane discipline (P35-R4 shape carried): one commit per step `phase36 36.X:`; sidecar per step `kernel/logs/solo-integration/r36-*-*.cmd.txt`; ledger rows here only, appended at table end; no `cargo fmt --all`; no PR — the lane branch is the deliverable; `git pull --rebase` before push; disjoint file ownership (36.1 `shared/`+`kernel/src/vm.rs`+`syscall`+`libveridian`+`vmm_smoke` kick legs; 36.2 `init/`+`shared/src/slot_layout.rs`; 36.3 `kernel/src/{cap,iommu,platform,arch}`+`shared`; 36.4 `vmm_smoke/`+`init`+runner/logs; 36.5 `kernel/src/{acpi,platform,arch}`+`vmm_smoke`; 36.6 `kernel/src/iommu`+`virtio/handoff`; 36.7 docs/logs). |
| P36-R6 | The phase's exit gate is **36-rev** — the internal adversarial + fidelity review row. Phase close requires the review signed *and* H/T legs green; K legs pending never block close. |

## Amendments named by this plan

| ID | Row | Content (PROPOSED) |
|---|---|---|
| **A-36-1 `SYS_VCPU_KICK`** | 76 | New door on a `Vcpu` cap: latch `kick_pending`; resident (`Entered{cpu}`) → cross-CPU IPI on the named vector; non-resident → flag consumed at the next exit/entry; the consuming run exits `VmExit::Kick` → `VCPU_RUN_EXIT_KICK`=16. Semantics: coalesced/idempotent on an already-latched flag; typed refusals (wrong type, dead cap, outside claim authority); no latency bound promised (P36-R2). |
| **A-36-2 `SYS_INTERRUPT_MSI_BIND`** (name TBD by the amendment text) | 77 | New door minting a singleton `Interrupt` cap per claimed-device message-signaled vector: `(device_handle, table_index, notification, badge, out_slot)`; kernel allocates an IRTE index per DQ-36-4, programs the authored `(vector,dest)` payload + IEC, records the vector→binding dispatch entry, and returns the remappable-format message addr/data the VMM publishes to the guest (`encode_remappable_msi_address`). Refusal matrix: IR unarmed → refused by name; index band exhausted → refused; device not claimed / caller not the claim authority → refused; cap kind absent → refused. `SYS_IRQ_ACK` on an MSI cap re-arms the vector's binding (no IOAPIC line; singleton rule verbatim). The claim-mint contract edits `cap/space.rs`'s "MSI/MSI-X deliver no cap" note to name this door. |
| **A-36-3 INTx authoring** | — | No row: authoring consumes the already-parsed MADT ISOs — `author_endpoint_irqs` verdict journal gains `Authored{gsi,trigger,polarity}`; the bind-door RTE program honors the authored trigger/polarity/destination instead of the fixed masked/physical/edge/high shape; a `PciMsi*`/`LegacyIsaLine` source's authored config rides the `Interrupt` cap's record. |
| **A-30-1 `SYS_VCPU_SREGS` (row 72)** | named, not consumed | Stays parked — DQ-31-3's trigger (first K-capable phase opens) has not fired; the append point stays reserved. |

## Steps

| Step | Description | Evidence | Depends on |
|---|---|---|---|
| 36.1 | **A-36-1 `SYS_VCPU_KICK` — the kernel door + contract + ModelOnly leg.** `shared/src/syscall_abi.rs`: row 76 allocated + `VCPU_RUN_EXIT_KICK`=16 appended (the delegated ABI append — 30.6 precedent). `kernel/src/vm.rs`: `kick_pending` on the vcpu object; `VmExit::Kick` + encode; the `svm_vcpu_run` exit fold consumes the flag before `ExternalInterrupt` (INTR intercept already armed per DQ-29-8 — the consume is at the fold, never inside `vmrun`); ModelOnly arm `pause_pending → Pause; kick_pending → Kick; else Halt`. `syscall/mod.rs`: the door — typed cap lookup + the `SYS_VCPU_PAUSE`-shaped owner gate → `VcpuRunState` latch: `Parked` → flag; `Entered{cpu,runner}` → flag + `send_ipi_to_logical(cpu, KICK_IPI)` (vector named by A-36-1 — the 250–252 cluster is taken; allocation recorded in the amendment); dead cap → typed refusal; coalesced second kick → `Ok`. `vmm_smoke`: the kick legs — kick a parked vcpu → next `VCPU_RUN` returns class 16; kick on a dead cap → refused; double-kick coalesced; `SREGS`-style gating on a `Vm` cap → refused. `libveridian` shim. T leg: the ModelOnly consume-at-entry chain on stock TCG. K leg (r36-k): resident kick interrupting an in-flight `vmrun`; kick-under-load ordering. | **H+T** (resident-IPI leg K) | — |
| 36.2 | **The claim-span contract (the G4 class fix).** `init/src/loader.rs` + `shared/src/slot_layout.rs`: (i) the spec declares the claim-window region bound (a `claim_window` span field on the spec, naming TBD — the disposition rules the exact shape; the span is a bound, not a slot list); (ii) resolve-time preflight enforces every computed claim window against every declared non-claim slot — the DOMAIN_SERVICE band 96–102, sync pairs, anchors, stage/grant/evidence slots (DOMAIN_DMA_EVIDENCE 71–73), plus window-vs-window as today; violation → typed refusal at spawn, recorded verbatim. (iii) Allocator-aware placement: windows land inside the declared span, never sprawl — the e1000 `40..110`-over-`48..55` and vfs `600..642`-over-`600..639` shapes are the regression pins. Host pins on the three recorded collision shapes + a disjoint-OK control. | **H** | — |
| 36.3 | **A-36-2 kernel side — the `SYS_INTERRUPT_*` extension (row 77).** `shared/` + `kernel/src/cap/` + `kernel/src/iommu/` + `kernel/src/arch/x86_64/`: (i) the mint door — lazy per-vector singleton `Interrupt` caps into the caller's destination slot; claim authority via the handle's CDT liveness + owner gate; typed refusal matrix (IR unarmed / index band exhausted / unclaimed device / cap absent). (ii) The IRTE payload — `encode_irte` authored `(vector,dest)` on the allocated index + IEC invalidation verbatim; the sid-indexed parked entry untouched (P36-R3); the MSI-X index band per DQ-36-4. (iii) The dispatch — the reserved IDT vector band (above `IRQ_BASE`+`MAX_IRQ_LINE`, below the IPI cluster) routes vector→binding→`signal_and_consume`; `SYS_IRQ_ACK` on an MSI cap = re-arm of the binding slot. T legs: `intremap=0` and no-unit refusal verbatim under the pt runner; `intremap=1` authored journal lines (`IRTE authored … index … vector …`); **stretch leg per DQ-36-7**: kernel-observed MSI delivery — the vmm writes the authored remappable entries into the real MSI-X table via its IoMem mapping, drives a completion through the claim's working surface, the bound notification observed — recorded verbatim whatever QEMU yields; the refusal floor is the committed shape, delivery is the stretch. | **H+T** (refusal committed; delivery stretch) | 36.2 |
| 36.4 | **The vmm MSI/MSI-X passthrough.** `vmm_smoke/src/pt/`: cfgshadow un-excision — MSI(`0x05`)/MSI-X(`0x11`) become authored caps in the guest chain (DQ-33-4 closes by A-36-2); the shadow serves real cap registers; the MSI-X table page policy per the ruling (authored-write shadow vs passthrough — a guest-written raw address faults at the IOMMU either way, P36-R3); `PtDoor` gains the row-77 verb; pt legs exercise per-vector bind → notify → inject on the model (vblk MSI-X, e1000 MSI). `init/` + runner: ptvblk intremap=1 the authored cap chain in the DDENV corroborate + the refusal legs intremap=0; T = authored-chain + refusal evidence; K = guest-observed table programming + `VM_INJECT` delivery + latency (r36-k). | **H+T** (guest-observed halves K) | 36.3 |
| 36.5 | **A-36-3 INTx trigger/polarity/destination authoring.** `kernel/src/acpi` + `platform/iommu_wiring.rs` + `arch/x86_64/ioapic.rs` + `vmm_smoke`: the parsed `InterruptOverride` records reach authoring — `author_endpoint_irqs` verdict journal `Authored{gsi,trigger,polarity}`; the bind door programs the RTE's trigger/polarity/dest fields from the authored record (the fixed `configure_irq(irq, vector, 0, masked)` shape extends, not replaces); the ioapic model consumes authored trigger semantics (n-32-1's masked-edge/vector-match conventions become authored-behavior legs — recorded verbatim first). T on q35: the authored set recorded verbatim (ISOs present or absent — conforming defaults named by the amendment). | **H+T** | — |
| 36.6 | **Dispositions + hygiene — the 35 minors land.** (i) m-35-1: `nonzero_fault_snapshot` gains requester scoping (FRCD hi-qword requester-id vs `vtd_source_id(bdf)`); (ii) m-35-2: `disarm_queue_for_bdf` cuts `iommu_domain` on every active entry, armed or not — the stale-stamp map channel closes; (iii) m-35-3: the door-side closing `drain_faults` pass lands (or the P35-R2 wording narrows — the ruling picks); (iv) n-35-1..3 recorded verbatim; (v) any 36.1–36.5 minors absorbed. Pins `r36_6` (structural). | **H**+doc | 36.1–36.5 |
| 36.7 | **Amendment ratification + r36-k record + carries + doc tails** (the 35.5 analog — doc + structural H pins). (i) A-36-1/A-36-2/A-36-3 drafted and ratified into `R0_E1` (rows 76/77 appended ALLOCATED; exit-class 16; the MSI ack semantics; the INTx authored-config text); (ii) `kernel/logs/r36-k/NOTES.md`: every parked leg carried verbatim (K-1..K5, 31-K1..K6, 32-K1..K5, 33-K1..K3, 34-K1, 35-K1) + **36-K1** — the roadmap's Phase-36 guest legs verbatim (resident kick under load / kick ordering vs injected interrupts; guest-observed MSI-X delivery + `VM_INJECT` latency; MSI-X storm; the ptvblk/e1000 guest-visible cap-chain behavior; INTx authored-trigger behavior under a real guest) with every kernel prerequisite re-pointed at the landed mechanism; (iii) carries sweep — every open finding re-dispositioned incl. the MSI surface's edge cases (index-band exhaustion posture; a guest guessing a foreign index → SID-verification fault; vector-band collision with a bound line); (iv) doc tails — `RING0_ROADMAP` Phase-35 close-out + Phase-36 direction; `HYPERVISOR_STATE`/`IOMMU_STATE` status tails. Pins `r36_7` (structural). | doc + **H** | 36.1–36.6 |
| 36-rev | **Internal adversarial + fidelity review** (the exit gate — P36-R6): the kick's authority model (can a foreign claim kick a resident vcpu? the owner-gate proof), the MSI mint's provenance (can a caller mint vectors for a device it doesn't own? index-band exhaustion → denial-of-cap surface), the IRTE authoring's fail-closed shape (IR absent → refusal never a compat write; a foreign index → SID-verification fault), the claim-span preflight's completeness (every declared-slot family enumerated — is the check the set of declared slots or a closed list that can drift?), the INTx authored-config's reach (does anything still program a fixed RTE?), kick-vs-pause/exit-class collisions, pt non-regression (INTx chain byte-identical where no MSI path is exercised), diff hygiene vs plan scope. | review | all |

**Verification gates every implementation step names** (the standing
set): `cargo check -p veridian-kernel --target x86_64-unknown-none` +
the milestone triple `r02b-i1-logical-topology,pci-program,
iommu-program-confirm` (+ `hypervisor-svm` — 36.1 touches the Vm
surface) + `-p veridian-shared -p init -p libveridian -p vmm_smoke
-p vfs_server`; host suite `cd /tmp && RUST_MIN_STACK=16777216 cargo
test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/
Cargo.toml` — entry baseline **2218/0/19** at `fc2fa63`; the suite
count never decreases.

## Carries — open deferrals + findings dispositioned

| Deferral / finding | Origin | Disposition |
|---|---|---|
| **The roadmap's Phase-36 guest legs** (resident kick under load; guest-observed MSI-X delivery + injection latency; MSI-X storm; INTx authored-trigger guest behavior) | roadmap 36.1–36.4 K rows | **K-parked run-ready — 36-K1** verbatim at 36.7; the kernel halves (kick door, per-vector mint, IRTE authoring, authored RTE) are this phase's H/T legs; every guest-observing leg stays K-gated. (Executed at 36.7 — **36-K1** recorded verbatim in `kernel/logs/r36-k/NOTES.md`, every kernel prerequisite re-pointed at the landed mechanism — kick door row 76, per-vector mint row 77 + authored IRTEs, authored RTEs; the guest-observing halves stay K-gated.) |
| **Claim-window/claim-span contract class** (P33-R4 per-page mint drift swallowing spec slots — e1000 `40..110`/`48..55`, vblk `64..70`/`67-69`, vfs `600..642`/`600..639`; commits `21ff5f8`/`d47d762`) | review G4 | **Decided here — 36.2** — the declared-span contract + resolve-time preflight; precondition for the A-36-2 mint-surface work (DQ-36-6). (Confirmed landed at 36.7 — every spec's declared span admits its real computed windows on TCG; the vmm `420→833` relocation is recorded as the fourth dormant-collision instance — the class is the architect's ruling input, no open defect.) |
| **m-35-1..3 minors** (probe verdict not requester-scoped; disarm skips active-unarmed stamped entries; claimed-but-absent door-side drain pass) | 35-rev | **Landed — 36.6** (report-not-fix candidates promoted to fixes — same `iommu`/`handoff` surface A-36-2 touches; DQ-36-9). (Confirmed at 36.7 — the requester-scoped probe, the every-active-entry stamp cut + in-hold map re-validation, and the closing drain pass are all in verbatim evidence at `kernel/logs/r36-6/`.) |
| **MSI/MSI-X authoring + delivery; `SYS_VCPU_KICK`; trigger/polarity; async channel** | R0_8 §7.1–7.3/§11; roadmap 36; P35 carry | **Decided here — this phase is the named landing** (36.1/36.3/36.4/36.5); DQ-33-4's excision lifts via A-36-2 at 36.4 — recorded, not silent. `SharedFrame`/in-process models stay out of scope. (Confirmed at 36.7 — landed 36.1 (kick + class 16) / 36.3 (row-77 mint + authored IRTEs + MSI `IRQ_ACK` re-arm) / 36.4 (vmm passthrough + the bounded cfg extension; excision lift recorded in `R0_E1`'s Phase-36 amendments) / 36.5 (INTx authoring); MSI *delivery* is the K carry — `36-K2`. The async channel was consumed by no step — **carried unchanged** as its own item.) |
| `s5.1-ir` gate (IOAPIC-source sid `0xff00 > 2047`) | 27.1/28.4 | **Unchanged** — names INTx *delivery* under IR-on; A-36-2's MSI path is unaffected (a claimed device's own sid — e.g. vblk `0x18` — is < 2047, so device IRTEs program where IOAPIC-source entries cannot); no `IR_TABLE_MAX_SID` widening without an R0_6 amendment (Phase 37/HW decides). (Confirmed at 36.7 — unchanged; the MSI path landed exactly as the row reads: authored device IRTEs sit in the kernel band at indices 255/254 — `sid=0x10`/`sid=0x18` < 2047.) |
| A-30-1 row 72 (`SYS_VCPU_SREGS`) | DQ-31-3 | **Parked** — trigger unmet (still no K box). (Confirmed parked at 36.7.) |
| Rows 78–79 | allocation table | **Reserved** — row 77 consumed by A-36-2; 78–79 never allocate without an amendment. (Confirmed at 36.7 — rows 76/77 appended ALLOCATED in `R0_E1`; 78–79 stay reserved verbatim.) |
| **G-19-1 reclaim thread** (R-20-1: dedicated reclaim context, IF=1); the deferred-reclaim storm evidence | P19/P20; DQ-35-2(a) | **Carried, unchanged** — DQ-35-2(a) ratified door-boundary contexts; the storm evidence cannot exist on this box (QEMU TCG MissingInvariantTsc — `storm-tcg-attempts.cmd.txt`; `-smp 4` unreachable) and the dedicated thread stays deferred until a real need lands; K/HW-parked. (Confirmed at 36.7 — carried unchanged.) |
| `SYS_VIRTIO_*` OwningRoot check; DQ-27-8; F-13/F-15; 28.6 deferrals (a)+(b); F-30-05-3; N9; 31.2/31.3 pins; n-31-6 `STORE_CHUNK` | prior DQs/reviews | **Left open** — carried unchanged; F-15's substance stays the K leg (the 36.3/36.4 bind legs exercise `INTERRUPT_BIND`/`IRQ_ACK` on MSI caps but the driver's IRQ loop that F-15 names stays K); promoted in `kernel/logs/r36-k/NOTES.md`. (Confirmed at 36.7 — F-15's substance stays the 32-K2/36-K2 legs, carried verbatim there.) |
| Forced-exit doorbell honesty row; I.3B multi-AP KVM HOLD; 25.12 HW run; 24.7 external review | prior | **Unchanged** — same missing K substrate / user-owned. (Confirmed at 36.7.) |
| F-22-12; F-22-1; G-19-2b | P22/P19 | **Left open** — roadmap 39/37–41 as before. (Confirmed at 36.7 — F-22-9's wrapper table re-stamped current at 36.7 with rows 76/77's wrappers named.) |
| n-32-1 IOAPIC eoi/masked-edge semantics; n-32-2 straddling cfg writes; the flat-file IOAPIC access-shape question | 32-rev conventions | **Carried verbatim** — K-settled at first K boot, per the r36-k convention block; n-32-1's semantics get authored-trigger consumers at 36.5 (recorded, then consumed). (Confirmed at 36.7 — the authored bindings + the n-32-2 verbatim record live in `r36-k`'s convention block; the flat-file IOAPIC question stays a first-K-boot settle.) |
| n-34-2 in-flight-DMA residual (VT-d invalidation does not fence posted writes) | 34-rev, 35.4 | **Unchanged** — documented-unfenceable; the bounded-poll + fault-probe posture stands. (Confirmed at 36.7.) |
| n-35-1..3 (queue-index-0 probe; Quarantined-unconfirmed wedge window; transient attach refusal between anchor-death and reclaim) | 35-rev | **Recorded verbatim at 36.6** — notes, not majors; the quarantine-unconfirmed wedge stays fail-closed by design. (Re-dispositioned at 36.7 — **n-35-1 carried forward to a 37.x lane** (the `armed_notify_for_bdf` signature change — TCG only ever arms queue 0, unexercised in evidence); n-35-2 stays recorded by-design; n-35-3 stays the self-healing documented posture.) |
| `containment_confirmed` on real silicon | P26; DQ-35-5(a) | **Unchanged** — the flag reports emulated-VT-d proof; real-silicon containment → Phase 37. (Confirmed at 36.7.) |
| **MSI delivery on real silicon; guest-observed kick ordering** | roadmap 36 exit | **Phase 37/K** — the exit's gated half carried verbatim; this phase's exit is code + refusal + authored state on T. (Re-dispositioned at 36.7 — the legs are now named in `r36-k`: **36-K2** (delivery on real silicon — the 36.4 floor verbatim, arm `readback=0x80018411`), **36-K3** (authored IRTEs on real VT-d), **36-K4** (authored INTx on a real APIC), K-36-1/K-36-2 (kick ordering).) |
| **MSI surface edge cases** (index-band exhaustion posture; a guest guessing a foreign index; vector-band collision with a bound line) | plan row 36.7(iii) | **Dispositioned at 36.7** — (i) exhaustion is the typed `SYS_ERR_MSI_BAND_EXHAUSTED` refusal, fail-closed (host-pinned `r36_3`); (ii) a foreign-index guess faults on SID verification — authored IRTEs are `SVT=ALL`/`SQ=FULL` bound to the real sid, fail-closed by hardware (36-K3's leg); (iii) vector-band collision is ruled out by construction — `MSI_VECTOR_BASE`=152/`_COUNT`=16 sits above the IOAPIC ceiling and below the IPI cluster, and the `(claim,index)` dedupe refuses a second bind to the same vector. |
| r36-4 `cap@0x0x98` double-0x print | r36-4 flag | **Landed — 36.6** — the vmm chain walk prints `cap@0x98:0x11` verbatim (`print_hex` carries its own prefix); exercised in 36.6's TCG evidence. |
| r36-1 `VCPU_KICK_IPI_VECTOR`=254 allocation flag | r36-1 flag | **Dispositioned record-only — 36.6** — the IRTE index-254 authored entry is the reserved last slot; non-blocking by the lane's own flag; no code change this phase (allocation recorded in `R0_E1`'s Phase-36 amendments for hygiene). |
| r36-3 covering-unit-absent cell | r36-3 note | **Dispositioned record-only** — the pt runner cannot exercise it (no unit → no endpoint records → claims fail pre-claim); refuse-path evidence, not a code defect; the shape is host-pinned (`r36_3_ir_absent_no_unit_and_unarmed`). |
| r36-5 architect-ruling flags (hand-minted Interrupt singletons off the `0xFF0000` range cap bind with the fixed shape; `mint()` badge-mask discards upper bits on Interrupt mints; `dest` authored 0 unconditionally) | r36-5 flag | **Dispositioned record-only — carried for the architect's ruling** — named, not hard-failed; the badge discard is deliberate forge-path closure; `dest=0` is the UP shape (MADT ISOs carry no destination field). |
| r36-2 vmm `stage_span` 420→833 relocation | r36-2 ruling flag | **Dispositioned — landed in-lane at 36.2** (the grown band relocated to 833..890; 420..444 goes free again); the dormant-collision pattern — fourth instance of the P33-R4 class — is **recorded for the architect** as a 36-rev ruling input. |
| n-35-1 probe doorbells queue index 0 | 35-rev / r36-6 | **Carried forward — a 37.x lane** — the fix touches `armed_notify_for_bdf`'s signature + callers; TCG only ever arms queue 0 so it stays unexercised in evidence (the n-35-1..3 row above). |
| `IPC_TIMEOUT_ARMED` COM1 print throttle | TRACK-U hygiene line | **Hygiene carry — unchanged** — a debug-output throttle, not a mechanism; carried forward (TRACK-U-NATIVE-USERLAND.md). |
| the in-init fb+PS/2 shell | TRACK-U fixture note | **Fixture note — carried** — stays as the display-profile fixture; no kernel/ABI surface this phase. |
| MSI(0x05) delivery path — dead letter until a device requires it; MSI-X path is the armed one | 36-rev (m-36-2) | **Carried — 36.8** — the authored MSI(`0x05`) pair (`authored[]` cap entries + `WriteVerdict::MsiProgrammed` shadow commits) is unreachable end-to-end: no door leg publishes the authored addr/data into a real MSI capability, and the e1000's MSI cap is structurally unarmable through the bounded door (MSI-X works because the table lives in the BAR window, not the cap). Recorded verbatim at 36.8 — re-open only when a device requires the MSI message-write path. |

## Design questions (provisional — flagged for architect disposition)

- **DQ-36-1 The kick delivery shape.** **(a) flag + resident IPI —
  recommended** (the roadmap's A-36-1 verbatim): `Parked` → flag
  consumed at the next exit/entry; `Entered{cpu}` → flag +
  `send_ipi_to_logical(cpu, …)`; **(b) flag-only**: no IPI — a
  resident vcpu observes the kick only at its next natural exit —
  cheaper, but loses the interrupt-the-vmrun semantic the VMM's
  injection path needs (an ioapic `notify` whose guest is running
  must exit for `VM_INJECT` to matter); **(c) forced unconditional
  exit**: every kick sends an IPI even to a vcpu mid-exit — heavier,
  no semantic gain over (a).
- **DQ-36-2 The kick exit class.** **(a) new class 16
  `VCPU_RUN_EXIT_KICK` — recommended**: the consuming run reports
  `Kick` distinctly; the VMM's dispatch never confuses it with a
  host-vector `ExternalInterrupt`; **(b) reuse `ExternalInterrupt`
  with a synthetic vector**: no ABI growth but conflates the
  contract's channel with guest-observable interrupt traffic —
  rejected on semantics; the exit-class table is additive (1–15
  allocated, 16 free).
- **DQ-36-3 The per-vector mint shape.** **(a) a new mint-and-bind
  verb on row 77 — recommended**: `Interrupt` singletons mint
  door-side per claimed vector into the caller's named slot —
  `MAX_CLAIM_WINDOW`=76 and `INVENTORY_MAX_IRQ`=2 stand untouched,
  an MSI-X table (≤2048 vectors) never enters a window;
  **(b) claim-time mint capped at N vectors**: grows every claim
  window by the cap — structurally bounded but wasteful, and the
  guest's table-size is known only at runtime; **(c) extend row
  32's args**: the singleton line encoding has no room for
  `(device,index)` — a range-cap reinterpretation breaks the §5
  singleton rule.
- **DQ-36-4 IRTE index allocation for multi-vector MSI-X.** The IR
  table is direct-mapped (index = source-id, ≤`IR_TABLE_MAX_SID`
  =2047): **(a) a kernel-owned band — recommended**: indices from a
  reserved region above every populated sid (top-down free list),
  each programmed `SVT=ALL`/`SQ=FULL` bound to the device's real sid
  — a guest that guesses a foreign index faults on SID verification
  (fail-closed by hardware); **(b) the sid index only**:
  single-vector MSI works, multi-vector MSI-X does not — a smaller
  milestone, rejected for the pt fixtures (vblk carries MSI-X);
  **(c) a second table**: machinery this phase's evidence doesn't
  require.
- **DQ-36-5 The MSI vector band + ack semantics.** **(a) a reserved
  IDT band + vector→binding dispatch — recommended**: vectors
  allocated from a region above the IOAPIC ceiling
  (`IRQ_BASE`+`MAX_IRQ_LINE`) and below the IPI cluster (250–252);
  the vector's IDT entry resolves the binding and signals the bound
  notification (`trigger_hardware_interrupt`'s shape); `SYS_IRQ_ACK`
  on an MSI cap re-arms the binding slot (no IOAPIC line — edge
  semantics; the singleton rule verbatim); **(b) one vector per
  device, shared across vectors**: halves the band but loses
  per-vector routing — the notification badge can still carry the
  index if a future phase needs it; (a) is the general shape.
- **DQ-36-6 The claim-span contract's phase.** **(a) lands as 36.2
  — recommended**: the P33-R4 class struck three times and A-36-2
  grows the mint machinery again — fix the placement contract
  before touching it; **(b) a later cleanup phase**: the lazy mint
  never enters windows, so the bug class does not block the MSI
  door directly — honest deferral, but it leaves the
  proven-recurring defect open while the surface churns.
- **DQ-36-7 The TCG MSI delivery attempt.** **(a) attempt —
  recommended**: under `intremap=1` the vmm writes the authored
  remappable entries into the real MSI-X table (IoMem-mapped BAR)
  and drives a completion; if QEMU's remappable-interrupt path
  delivers, the bound notification fires — kernel-observed MSI
  delivery on T, a stronger-than-roadmap cell (roadmap commits only
  the refusal floor); recorded verbatim whatever QEMU yields — a
  non-firing QEMU is the documented floor, never a fabricated
  marker; **(b) refusal-only**: the roadmap verbatim — committed
  either way.
- **DQ-36-8 Ordering vs K.** Does anything in this phase gate on
  the AMD box? The plan's read: **no** — kick door/flag/consume is
  H+T (resident-IPI forcing a `vmrun` exit is K); MSI kernel side +
  refusals are H+T (guest-observed delivery + injection latency is
  K); INTx authoring is H+T (guest behavior is K). 36-K1 records
  the parked legs run-ready. Flagged for confirmation, not silently
  assumed.
- **DQ-36-9 The m-35 minors' placement.** **(a) land at 36.6 —
  recommended**: the three minors sit on the same `iommu/mod.rs`/
  `handoff.rs` surface A-36-2 touches; cheap, verified by the
  existing fixtures; **(b) carry to a lifecycle pass**: the 35-rev
  report-not-fix classification stands — honest, but keeps live
  defects (the stale-stamp map channel) open while the interrupt
  surface grows over the same region.

## Out of scope

Any guest instruction executing (all guest-observation legs
K-parked, run-ready — P36-R1); the resident-IPI leg interrupting a
real `vmrun` (K); guest-observed MSI delivery + `VM_INJECT` latency
(K); MSI delivery on real silicon (37 — the exit's gated half);
`IR_TABLE_MAX_SID`/`s5.1-ir` widening (an R0_6 amendment — 37/HW);
`SharedFrame`; in-process models (a `vmm/` crate — DQ-31-2
doctrine); a ring-3 port-I/O door; Intel/VMX (41); a dedicated
reclaim thread unless a ruling re-opens DQ-35-2 (the storm evidence
is impossible on this box); compat-format MSI under any posture
(P36-R3); rows 72/78–79; `cargo fmt --all`; `docs/ring0/`
normative text (status tails + the delegated ABI append excepted);
ledger rows in PLAN-PHASE35 (closed); hot-unplug beyond the
anchor-revoke cascade; PHASE4's private-broker manifest churn.

## Ledger

| Step | Outcome | Status | Commit |
|---|---|---|---|
| 36-plan | **Plan draft — the interrupt-door completion phase.** Read order executed: PLAN-PHASE35 in full (the format + ruling style + ledger convention; the P35 carries-table rows naming Phase-36 territory verbatim — "MSI/MSI-X authoring + delivery; SharedFrame; in-process models; SYS_VCPU_KICK; async channel; trigger/polarity → Phase 36 — unchanged … DQ-33-4 stands") + its 35-plan ledger row (the read-order narrative model); `REVIEW-INTERNAL-PHASE35-2026-09-21.md` (SOUND 0c/0M/3m/3n — m-35-1 requester-scoping, m-35-2 active-unarmed stamp, m-35-3 absent closing drain pass; n-35-1..3 recorded); `kernel/logs/r35-k/NOTES.md` in full (carried K legs K-1..K5/31-K*/32-K*/33-K*/34-K1 + 35-K1; the drain-prerequisite record — the re-point model for the 36-K set; K-leg conventions n-32-1/doorbell-not-gated/flat-file); `docs/ring0/RING0_ROADMAP.md` :765-826 (Phase-34/35 close-outs; the Phase-36 direction sentence); the roadmap's Phase-36/37/38 rows verbatim from `PLAN-ROADMAP-PHASES-28-42.md` @ `487ce77` (file absent at HEAD — same reach path as p35-plan: A-36-1 kick IPI-or-flag; A-36-2 `SYS_INTERRUPT_*` per-vector caps + kernel-authored IR message + fail-closed refusal; A-36-3 INTx trigger/polarity from _PRT/MADT; steps 36.1-36.5; exit = kick live on K + A-36-2/3 code+refusal on T + silicon MSI → 37); `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` §3 + R-LDD-8/9 (the Phase-36 gains named; H/T/K/HW honesty); `docs/ring0/R0_8_DRIVER_DOMAINS.md` §5 (singleton rule)/§7.1 item-4 (no async channel — the kick's gap)/§11 deferrals; `docs/ring0/R0_6_IOMMU_DESIGN.md` §5.3/§5.4 (IR-indexed MSI required; untranslated-MSI rejected for passthrough); `shared/src/syscall_abi.rs` (rows 71-79 verified; `VCPU_RUN_EXIT_*` 1-15 → KICK=16 additive; BIND=32/ACK=36/`CAP_TYPE_INTERRUPT`=9); `kernel/src/vm.rs` (`VcpuRunState` latch + `pause_pending` precedent + `VmExit::encode` + `svm_vcpu_run` INTR-intercept arm + `cpu != 0` BSP bound); `kernel/src/syscall/mod.rs` (`SYS_INTERRUPT_BIND` reap-then-insert + `BOUND_INTERRUPTS[16]` + `configure_irq(IRQ_BASE+irq)`; `SYS_IRQ_ACK` singleton gate; `trigger_hardware_interrupt` vector-side signal+consume; `SYS_VCPU_RUN`/`PAUSE` door shape); `kernel/src/iommu/` (`intel_ir.rs:56-59` parked `0xFD`/`0` per DQ-25-8; `intel_encoding.rs` ~860-980 `encode_irte_fixed`/`encode_remappable_msi_address` `VTD_MSI_HEAD=0xFEE<<20`; `intel_vtd.rs` `program_device_irte` note-sid + IEC; `mod.rs` `GateIrteLease`/`attach_gate_program_irte`/`unprogram_irte_for_attach`/`nonzero_fault_snapshot`/`drain_held_binding`); `kernel/src/platform/interrupt.rs` (`PciMsi`/`PciMsiX` variants — policy-only today); `kernel/src/platform/iommu_wiring.rs` (`author_endpoint_irqs` verdict set — the `Authored{gsi,trigger,polarity}` extension point); `kernel/src/acpi/madt.rs` (ISO records already parsed — `InterruptOverride{polarity,trigger_mode}` :114, `MAX_MADT_OVERRIDES`=32); `kernel/src/cap/space.rs` (`ClaimSlot::Interrupt` ISA-singleton-only mint :2740-2800; "MSI/MSI-X deliver no cap until a contract amendment names the path" — the A-36-2 seat; `MAX_CLAIM_IOMEM_PAGES`=72/`MAX_CLAIM_WINDOW`=76 :999-1003); `kernel/src/cap/capability.rs:504` (`interrupt_singleton_line` — the `(end<<16)|start` encoding); `vmm_smoke/src/pt/` (cfgshadow excision `CAP_ID_MSI 0x05`/`CAP_ID_MSIX 0x11` + `DropClass::Excised=7` + `msix_cap()`; ioapic INTx chain `notify→RTE→VM_INJECT→EOI→IRQ_ACK` + `NotifyOutcome`/`EoiOutcome`; `PtDoor` surface; `barmirror` span proof; `pt_leg.rs` curated-BAR rationale :163-168 + `msix=` evidence print); `init/src/loader.rs` (spec request surface + base_slot placement + the ~1755-1791 preflight — window-vs-window only; the three recorded collision shapes); `shared/src/slot_layout.rs` (DOMAIN_SERVICE band 96-102 — the swallowed family); `shared/src/inventory.rs` (`INVENTORY_MAX_IRQ`=2/`MAX_IRQ_SOURCES` — why claim-time MSI mint is structurally rejected); `kernel/logs/solo-integration/storm-tcg-attempts.cmd.txt` (MissingInvariantTsc — the storm-evidence impossibility record); `tools/run-r35-pt-tcg.sh` (runner shape). Debt verdicts: G-19-1 storm evidence impossible on TCG → thread stays deferred; `SYS_VIRTIO_*` OwningRoot ratified no (DQ-26-3) → carry only; 28.6 endpoint-decay residuals structural/low → carry. Milestone recommended (DQ-36-1..9): kick door + claim-span contract + MSI/MSI-X kernel authoring + vmm passthrough + INTx authoring — every leg H/T-provable except the named K halves; step count 7 implementation/verification rows + 36-rev exit gate (35's exact shape + the claim-span precondition). | done | `phase36 plan:` |
| 36.1 | **A-36-1 `SYS_VCPU_KICK` (ABI row 76) + `VCPU_RUN_EXIT_KICK` (16) — the async vcpu door, landed.** `shared/src/syscall_abi.rs` + kernel twin `syscall/abi.rs`: row 76 allocated (`SYS_VCPU_KICK=76`, `SYS_DEVICE_RESERVED_76` kept per 30.6 precedent), class 16 appended after UNKNOWN=15, register-map row added. `kernel/src/vm.rs`: `kick_pending: AtomicBool` + `resident_cpu: AtomicU8` (sentinel `VCPU_RESIDENT_NONE`) on VcpuObject; `VmExit::Kick` → encode `(16,0,0)`; run entry publishes the mirror + consumes the flag BEFORE backend dispatch (TCG observes class 16 verbatim — the SVM nrips refusal sits past the consume); `svm_vcpu_run` fold consumes BEFORE `svm_exitcode_to_vmexit` (never host-vector ExternalInterrupt — DQ-36-2(a)); `entered_backend` gates currency so an entry-consumed kick writes NO §9.5 records; ModelOnly arm pause→Pause / kick→Kick / else Halt. `cap/space.rs`: `vcpu_kick` — PAUSE-shaped owner gate (Vcpu+WRITE+CDT) → `VcpuObject::kick` which `try_lock`s the latch for the dying refusal only (NEVER spins — the latch is held across in-flight vmrun), latches the flag, posts `send_vcpu_kick_ipi` when the mirror names a cpu (svm-gated). `syscall/mod.rs`: dispatch arm after SYS_VCPU_PAUSE. `arch/x86_64`: `VCPU_KICK_IPI_VECTOR=254` (250 preempt/251 TLB/252 pull/253 IRTE/255 spurious) + `send_vcpu_kick_ipi` + `isr_254` EOI-only stub + `set(254)` + dispatch arm. `libveridian`: `vcpu_kick` shim. `vmm_smoke`: kick legs (accept→class-16 consume→coalesce→consume-once→VM_DENIED on Vm cap→VM_INVALID dead slot). Runner: `tools/run-r36-1-tcg.sh` cloned from r30-6 (record frozen); r36-k/NOTES.md K-36-1/K-36-2 run-ready. Host pins `r36_1` ×10 (5 behavioral incl. kick-lands-while-latch-held never-spins pin + zero-currency pin; 5 structural). Suite 2234/0/19 (+19 doctests). TCG: 42-marker chain in order, §9.5 masks 0x0. | done | `phase36 36.1:` |
| 36.2 | **The claim-span contract (the G4 class fix) — landed.** `shared/src/slot_layout.rs`: `SlotSpan{base,limit}` (exclusive limit; `contains`/`contains_span`/`intersects`/`EMPTY`, all `const fn`). `init/src/loader/claim_span.rs` — the pure checker: `check_window(window, claim_span, reserved, prior)` orders ChildBounds → SpanEscape → ReservedSlot(slot) → WindowOverlap; `ReservedSpans::build` covers the declared non-claim child slots — bootstrap pair always, sync pair iff `sync`, DOMAIN_SERVICE band 96..=102 iff `service`, `reserved_slot` iff declared (conditional defense is load-bearing: the vmm's e1000 window 40..111 legitimately covers 73+96..102); `stage_demand_fits` + `elf_load_pages` make the staging half honest — real PT_LOAD pages + stack + DDENV refuse demand > `stage_span` before any mint, three in-loop `stage >= limit` guards stay fail-closed. `DriverDomainSpec` gains `stage_span`/`claim_span`/`reserved_slot` (stage_slot's u64 floor is now a bound); `spawn_unwind` sweeps `stage_span.base..stage_hi`; typed refusals recorded verbatim in the journal. Migration kept every green spec green — two spans had to move: **vfs stage `600..643`** (declared 639 was a comment; real demand ran to 642, bounded above by the assistant pair) and **vmm stage `833..890`** — THE LANE'S OWN COLLISION: honest bounds exposed vmm_smoke's real staging demand 420..473 had silently swallowed the e1000 anchors (445..449), tcg choreo/validate (450..464) and tcg staging (465..489); tcg choreo slots are ABI-pinned, so the grown band relocated to the free range above assistant's 832 tail (420..444 goes free again). Host pins `r36_2` ×18: all three recorded collision shapes refuse at spawn (e1000 → ReservedSlot(48), vblk → ReservedSlot(67), vfs staging → `stage_demand_fits` false) + the disjoint-OK control on today's ptvblk geometry + precedence pinned. Gates: both `cargo check` legs clean; host suite **2218→2242/0/19** (never decreased); TCG `tools/run-r35-pt-tcg.sh` 3/3 `marker_chains=OK` — ptvblk+intremap=1 milestone shape verbatim (`[P35-DRAIN]` → `attach=Ok` → `quiesce=Ok` → `detach=Ok` → gen-2 settle), ptvblk+intremap=0 `attach refused rc=0xfffffffffffffff9`, pt byte-identical — zero spawn refusals on the real fleet. Sidecar `r36-2-claimspan.cmd.txt`; evidence `kernel/logs/r36-2/`. Ruling flag: the vmm 420→833 relocation (fourth instance of the class, dormant because no runner co-stages vmm+tcg). | done | `phase36 36.2:` |
| 36.3 | **A-36-2 kernel side — `SYS_INTERRUPT_MSI_BIND` (ABI row 77), landed.** `shared/src/syscall_abi.rs` + kernel twin `syscall/abi.rs`: row 77 allocated (76 taken by 36.1), `SYS_ERR_MSI_IR_ABSENT`/`_BAND_EXHAUSTED`/`_KIND_ABSENT` (u64::MAX-16..18) + register-map row (RDI=handle, RSI=table_index, RDX=notification, R10=badge, R9=out_slot; out RDX=addr, R8=data); `BoundInterrupt.msi: Option<MsiRoute>` + `MSI_VECTOR_BASE=152`/`_COUNT=16`/`_TOP=168` (above `IRQ_BASE`+`MAX_IRQ_LINE`≈151, below the IPI cluster 250–254 — DQ-36-5(a)). `cap/space.rs`: `interrupt_msi_bind` — slot-matches-handle → VirtioDevice+WRITE → CDT liveness + `(bound_gen, owner_root)` claim-authority gate (SYS_DEVICE_CFG shape) → BDF decode (tagged→claim target; working→handoff entry) → table_index bound → PciMsi/PciMsiX kind check over the record's declared sources → Notification+WRITE+`cap_usable` → empty out-slot → `msi_vector_alloc` → (claim,index) dedupe → `iommu::msi_bind_route` → registry insert → `insert_derived_cap` singleton `(v<<16)|v` CDT-child of the handle → `bind_cap` → `note_bound_cap_use`; typed refusal matrix verbatim, unwind restores on late failure. `iommu/`: `IrteBand{base=max_sid+1, entries}` top-down free-map (≤64 slots; include_all → empty), `encode_irte_authored` = `encode_irte_fixed` with SVT=ALL/SQ=FULL on the real sid, `program_msi_irte`/`unprogram_msi_irte` journal `IRTE authored … index … vector …` + IEC, refusal on `index==sid` (parked entries untouched — P36-R3); `unbind_irq_lines_for_claim`/reap free band index + vector. `arch/x86_64/idt.rs`: isr_152..=167 stubs → `trigger_hardware_interrupt` (vector→binding→`signal_and_consume`). `SYS_IRQ_ACK` gains the MSI branch BEFORE the line-ceil refusal (`msi_rearm` + journal). `libveridian`: `interrupt_msi_bind` shim. `vmm_smoke` msi leg post-teardown pre-choreo: e1000 index-0 + vblk index-1 binds on PT_I2D_SLOT badges 1<<40/41, ack re-arm leg, dedupe refusal, MSI-X cap-chain walk → real table write via claim IoMem + doorbell, `observed badges=` verdict from accumulated i2d_seen. Host pins `r36_3` ×12 (refusal matrix, band exhaustion, top-down + sid guard, mint+teardown, dead-notif reap, resources-list path, encode shape, row-77 wiring, no-compat-fallback). TCG `tools/run-r36-3-msi-tcg.sh` 4 cells × 3/3 `marker_chains=OK`: intremap=1 verbatim mint (`IRTE authored … index=255 vector=0x98` / `index=254 vector=0x99`, `bound addr=0xfee01ff0/0xfee01fd0 data=0x0`, `ack re-armed`, `dup refused rc=…ff0`, `msix table[1] wrote … readback=`, `doorbell ok`, `cap dead=1`); intremap=0 verbatim refusal (`pt msi e1000 refused rc=0xffffffffffffffef` = IR_ABSENT; zero authored IRTEs pinned); pt cells carry zero `pt msi vblk` (non-regression). **DQ-36-7(a) stretch: delivery NOT observed — `observed badges=0x0` on all iters; MSI-X Enable/Function-Mask sit above the cfg door's PCI_COMMAND reach so the function can't be armed in this fixture — floor committed, write evidence verbatim.** Ruling flag: MSI-X ctrl reach is 36.4's surface or stays K-parked. Gates: both cargo checks clean; host suite **2252→2264/0/19**. Sidecar `r36-3-msi.cmd.txt`; evidence `kernel/logs/r36-3/`; runner `tools/run-r36-3-msi-tcg.sh`. | done | `phase36 36.3:` |
| 36.4 | **The vmm MSI/MSI-X passthrough — landed incl. the architect-ruled bounded cfg extension.** `vmm_smoke/src/pt/cfgshadow.rs`: DQ-33-4 excision closed — MSI(`0x05`)/MSI-X(`0x11`) are authored caps in the guest chain (`authored[(cap_offset,cap_id)]` + `authored_caps()`; `hidden` stays empty — the splice machinery never runs on them); the shadow serves real cap registers. Write policy: MSI programmable fields (msg addr/data/PVM/ext-data) shadow-commit → `WriteVerdict::MsiProgrammed{cap}`; the MSI-X message-control dword forwards through the bounded door → `WriteVerdict::MsixMcForwarded{cap,mc}` (`MSIX_MC_DOOR_MASK=0xC000_0000`); MSI-X table-BIR/PBA dwords `Dropped{ReadOnly}`. MSI-X table page policy = PASSTHROUGH per plan ruling (vmm authors remappable entries via claim IoMem; guest raw addr faults at IOMMU either way — P36-R3). `pt/mod.rs`: `DoorEvent::CfgWriteMsixMc{offset,mc}` + `InterruptMsiBind{table_index,notification,badge,out_slot}`; `PtDoor` gains `device_cfg_write_msix_mc` + `interrupt_msi_bind` (the row-77 verb; 5 impls updated: RealDoor + MockDoors r32_3/r33_2/r33_3 + ScriptedDoor r32_6); `PtError: Display`. `pt/msi.rs` (new): `Msi` model — `Route{cap_slot,table_index,badge,addr,data,vector}` (≤4), `bind`/`program(vector)`/`notify(badges)→NotifyOutcome::Injected|Unprogrammed`/`ack`=IRQ_ACK re-arm; `MsiError` typed per leg. `pt_leg.rs`: msi phase — e1000 index-0 bind (badge 1<<40) → ack re-arm → dup refusal → `cap addr/data write verdict=` shadow writes; vblk (ptvblk) — cap-chain walk `pt msi vblk chain cap@0x…:0x…` → index-1 bind (badge 1<<41) → `msix table[1] wrote … readback=` → `device_cfg_write_msix_mc` arm → `doorbell`; verdict `pt msi observed badges=` + notify outcomes (`inject index=N vector=`/`unprogrammed`/`refused`) + `cap dead=`/`vblk cap dead=` probes. **Bounded extension (architect ruling, landed)**: `MSIX_MSG_CTRL_DOOR_MASK=0xC000_0000` in `syscall/abi.rs` + `shared/src/syscall_abi.rs` twin; `cap/space.rs` SYS_DEVICE_CFG write arm gains the second target — `door_msix_cap_offset(bdf)` (ecam.rs: bounded 32-hop chain walk, id 0x11, self-loop guard) must resolve → off-mask bits refuse (`value32 & !mask → Invalid`) → `door_cfg_write_msix_mc` RMWs Enable/FunctionMask, journaled `SYS_DEVICE_CFG: msix mc bdf=… off=… enable=… fmask=…`; the existing claim-authority owner gate covers all writes pre-BDF-resolution. `libveridian`: `device_cfg_write_msix_mc` shim. Host pins `r36_4` ×8 + rewritten r33_3/r32_3/r33_2 authored-cap pins: masked RMW commit/clear, off-target+off-mask refusals typed, claim-authority gate (foreign-root copy + dead generation), chain-walk matrix (found/empty/no-0x11/self-loop/bad-ptr), authored-set + verdict pins, bind→program→notify→ack model legs, bind refusal carries door code, source wiring ×9. Gates: both cargo checks clean; suite **2264→2292/0/19** (+19 doctests). TCG `tools/run-r36-4-vmmmsi.sh` (cloned r36-3) 4 cells × 3/3 `marker_chains=OK`: **ptvblk+ir1 — THE COMMITTED LEG LANDED**: `IRTE authored index=255/254`, `e1000 bound addr=0xfee01ff0`, `cap addr/data write verdict=MsiProgrammed`, `pt msi vblk chain cap@0x0x98:0x0x11 … 0x40:0x9` (MSI-X leads the un-excised chain), `vblk bound addr=0xfee01fd0`, `msix table[1] wrote … readback=0xfee01fd0`, `SYS_DEVICE_CFG: msix mc bdf=0000:00:03.0 off=0x98 enable=1 fmask=0` + `msix arm mc=0x80000000 readback=0x80018411` — **the arm reaches silicon state** — `doorbell ok`, `observed badges=0x0` — **delivery still not observed; the committed floor = authored-arm + write evidence, verbatim** (zero `pt msi inject`). ptvblk+ir0: `e1000 refused`/`vblk refused rc=0xffffffffffffffef` verbatim + chain corroborate still fires (cfg reads IR-independent) + authored=0. pt+ir1: e1000 bind arc + `badges=0x0` + `cap dead=1`, zero vblk. pt+ir0: `e1000 refused …ffef` + `IrAbsent`, authored=0. 12 boots, zero interleave retries. Ruling flag: `pt msi vblk chain` prints `cap@0x0x98` (double-0x — print_hex carries its own prefix; committed verbatim); delivery on TCG still unfired — K-leg candidate (real-silicon leg, K-36-x). Sidecar `r36-4-vmmmsi.cmd.txt`; evidence `kernel/logs/r36-4/`; runner `tools/run-r36-4-vmmmsi.sh`. | done | `phase36 36.4:` |
| 36.5 | **A-36-3 INTx trigger/polarity/destination authoring (no ABI row) — landed.** `platform/interrupt.rs`: `IrqTrigger`/`IrqPolarity` firmware-vocabulary mirrors + `IrqSourceOverride` + resolved `AuthoredIrqConfig{dest,polarity,trigger}` (Conforms never stored). `platform/device_tree.rs`: `irq_configs` — record-carried `[Option<AuthoredIrqConfig>; MAX_IRQ_SOURCES]` parallel to `irq_sources`; `author_irq_config` gates (undeclared source / Conforms / differing re-stamp → refused). `platform/iommu_wiring.rs`: `author_endpoint_irqs` parameter-threads `isos`; `Authored{line}` → `Authored{gsi,trigger,polarity}` (match on `iso.gsi == line` only — the probed 0x3C byte is the post-override GSI); defaults: ISO-declared as declared (`Conforms` → ISA edge/high), absent ISO → PCI-INTx level/low, `dest=0` always. `platform/wiring.rs`: `madt_iso_to_platform` + ISOs threaded through `apply_dmar_inventory_with_probes`; `install_from_madt` maps `topology.interrupt_overrides` (bounded `Vec<_, MAX_MADT_OVERRIDES>` inside try_call_once). `cap/capability.rs`: `InterruptAuthored` packed into `object_ref[63:32]` (present/level/low/dest) — the authored config rides the Interrupt cap's record; `mint()` preserves the parent's authored dword AND masks badge bits ≥32 (forge path closed). `cap/space.rs`: `ClaimSlot::Interrupt{line,authored}` + mint stamps `with_interrupt_authored`. `arch/x86_64/ioapic.rs`: `RteShape{dest,level,active_low}` + `configure_irq_shaped` (lo15 trigger, lo13 polarity, hi31:24 dest) — `configure_irq` delegates, the fixed shape extended never replaced. `syscall/mod.rs`: SYS_INTERRUPT_BIND reads `interrupt_authored()` → `configure_irq_shaped` (still masked-on-bind); marker ends `rte=authored(dest=,level=,low=)` or `rte=fixed`, pinned prefix verbatim. `main.rs`: `[P36-ISO] overrides=N` + per-ISO verbatim lines before the P27-IRQ loop. `vmm_smoke` ioapic: `pend` latch — masked level latches + delivers on unmask, masked edge drops (n-32-1's conventions as authored-behavior legs), eoi current-vector match unchanged; `pt_leg` gains the four `pt ioapic authored …` legs after `re-inject ok`. `tools/run-r36-5-tcg.sh` cloned from r35-pt (chains + sidecar + interleave-retry verbatim); `tools/run-r32-pt-tcg.sh` frozen marker updated to the new verdict shape. `kernel/logs/r36-k/NOTES.md`: n-32-1/n-32-2 verbatim records + 36.5 bindings. Host pins r36_5 ×12 (7 behavioral + 5 structural). Suite 2246/0/19 (+19 doctests) — 2234 base held. TCG grid 4 cells × 3 iterations, all marker_chains=present_in_order: `[P36-ISO] overrides=5` (irq0→gsi2 Conforms; irq5/9/10/11→same-numbered gsi ActiveHigh+Level), `dev=0x02 verdict=Authored { gsi: 11, trigger: Level, polarity: ActiveHigh }`, bound IRQ 11 `rte=authored(dest=0,level=1,low=0)`, `pend=0x800`/`pend=0x0` legs verbatim. Flag for the architect: hand-minted singletons off the 0xFF0000 range cap bind with the fixed shape (no authored bits); badge upper bits on Interrupt mints now discarded; `dest` authored 0 unconditionally (UP shape). | done | `phase36 36.5:` |
| 36.6 | **Dispositions + hygiene — the phase-35 minors landed (DQ-36-9(a)).** (i) m-35-1: `nonzero_fault_snapshot(&self, requester: Option<u16>)` — a nonzero hit's FRCD hi-qword requester-id is filtered vs `vtd_source_id(bdf)` (`hi & FRCD_SID_MASK`; mismatch `continue`s the scan); both probe sites scoped — `drain_held_binding`'s bounded poll and `revoke_device`'s PHASE4 probe — plus the free wrapper's delegation. (ii) m-35-2: `disarm_queue_for_bdf` gates `slot.bdf == bdf && slot.active` (armed or not) and ORs `slot.iommu_domain.take()` into the report — the stale-stamp map channel closes; the optional second half landed too — `map_domain_iova` gains `bdf` and re-validates `assignment_domain(bdf) == Some(domain)` inside the SMOKE_MANAGER hold before the map leg (the split-read TOCTOU closed on both halves; `dma_map_and_record` reads stamp+bdf in one table-lock hold). (iii) m-35-3 — the closing drain pass landed ((a) of the flagged choice): `quiesce_attached_hardware_leg` gains `space: &mut CapabilitySpace` and runs new free wrapper `drain_faults_for_space(space)` (`SMOKE_MANAGER.lock().drain_faults(space)` — CAP_SPACE → SMOKE_MANAGER verbatim; the free `drain_faults()` self-locks CAP_SPACE and would deadlock under the hold) strictly after the CE-clear leg and before the post_* writes, at BOTH call sites (door `Quiesced` + claim `Quarantined`); the door's write-back is live_pre-guarded so a drain-delivered fault's verdict wins over the claim's post state (mirrors `complete_drain_entry`). (iv) n-35-1..3 recorded verbatim in the sidecar (queue-index-0 probe; Quarantined-unconfirmed wedge class; transient attach refusal — all dispositioned record/self-healing, no code). (v) 36.x minors: the `cap@0x0x98` double-0x print excised (`cap@0x98:0x11` — `print_hex` carries its own prefix); the covering-unit-absent cell stays host-pinned (dispositioned record-only); r36-1's vector-254 flag + r36-5's three ruling items carried for the architect. Host pins `r36_6` ×4 (3 structural-ordered + live stamped-unarmed/map-refusal half; r34_6/r35_1/r35_2/r35_4 pins follow the new shapes). Gates: both `cargo check` legs clean; suite **2296/0/19** (+19 doctests) — 2292 base + 4. TCG non-regression (ptvblk+intremap=1, drain/handoff surface): `run-r35-pt-tcg` exit-124 marker_chains OK — scoped probe admitted the right-requester fault (`frcd …:0x…0018` = sid 0x18), `attach_ok drain_at=603 … detach_at=615` full shape, closing pass ran under the hold without deadlock; `run-r36-4` exit-124 marker_chains OK — chain prints `cap@0x98:0x11`, msix arm `readback=0x80018411`, badges=0x0 floor verbatim. Sidecar `r36-6-dispositions.cmd.txt`; evidence `kernel/logs/r36-6/`. Ruling flags: in-hold map re-validation (optional half taken — signature must stay regardless); drain-delivered verdict wins over the door's post_* (leg still Ok); n-35-1's queue-index fix deferred to a 37.x lane (signature-touching). | done | `phase36 36.6:` |
| 36.7 | **Sweep — amendment ratification + r36-k record + carries + doc tails.** `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`: §2 error table +`SYS_ERR_MSI_*` `MAX-16..18` (free band re-floored to `MAX-19`); §3.6 deviation items 14/15 (row 75 `RDX(out)`; row 77 `RDX`/`R8` out); §3.7 row 75 written out full (PCI_COMMAND `0x0407` ∪ bounded MSI-X msg-ctrl `MSIX_MSG_CTRL_DOOR_MASK=0xC000_0000`, claim-gated, journaled — the Phase-36.4 ruling ratified), rows **76/77 appended ALLOCATED** verbatim (A-36-1 `SYS_VCPU_KICK` flag+IPI+entry/fold consume; A-36-2 `SYS_INTERRUPT_MSI_BIND` args/returns/auth + the typed refusal matrix + the singleton/ack semantics), rows 78–79 stay reserved; §7 `SYS_IRQ_ACK` gains the MSI re-arm branch (edge semantics); §9 reserved sets updated; `### Recorded amendments (Phase 36 — A-36-1/A-36-2/A-36-3 + the bounded A-32-4 extension)` block landed — **DQ-33-4's pt-shadow excision lift recorded** + the TCG delivery floor verbatim (`msix arm mc=0x80000000 readback=0x80018411` arm reaches silicon; `observed badges=0x0`, zero `pt msi inject` → delivery stays the named K leg). `kernel/logs/r36-k/NOTES.md` rebuilt to final form (~2290 lines): r35-k carried verbatim (K-1..K-5 + §9.5 + 31-K1..K6 + F-22-9 current at 36.7 + 32-K1..K5 + 33-K1..K3 + 34-K1 + 35-K1, 36.7 deltas on the touched legs — 31-K5 un-excised chain / 32-K2 authored RTE / 33-K1 driver choice / K-3 kick-IPI class / 32-K5 MSI-binding teardown) + Phase-36 legs (**K-36-1**/**K-36-2** kick legs verbatim; **36-K1** the roadmap's Phase-36 guest text with every prerequisite re-pointed at the landed mechanism; **36-K2** the MSI/MSI-X delivery floor on real silicon; **36-K3** authored IRTEs under intremap on real VT-d; **36-K4** INTx authored on a real APIC) + n-32-1's 36.5 authored bindings + n-32-2's verbatim record + the new delivery-floor convention + carries re-affirmed at 36.7. Carries: all 16 plan rows re-dispositioned at 36.7 + **9 swept rows appended** — the MSI surface edge cases (band exhaustion = typed refusal; foreign index = HW SID-verification fault; vector-band collision ruled out by construction); r36-4 `cap@0x0x` print landed 36.6; r36-1 vector-254 + r36-3 covering-unit-absent + r36-5's three flags dispositioned record-only; r36-2 `stage_span` relocation recorded as the fourth dormant-collision instance (architect's ruling input); n-35-1 → **a 37.x lane**; `IPC_TIMEOUT_ARMED` throttle → hygiene carry; the in-init fb+PS/2 shell → fixture note. Doc tails: `RING0_ROADMAP` "## Phase-35 close-out and Phase-36 direction", `HYPERVISOR_STATE` "## Phase-36 status note", `IOMMU_STATE` "## Atualização da Phase 36" — status text only, no new normative prose. Sign-off prep: every 36.x ledger row verified citing verbatim artifacts (suite counts, log paths, verbatim markers). Host pins `r36_7` ×7 (structural: K-record completeness + conventions, carries marks + row count 25, R0_E1 amendment text, doc-tail needles, interrupt-door source seats, ledger placement). Gates: `cargo check -p veridian-kernel` + the scoped-features check clean; host suite **2297→2303/0/19 (+6)**. Sidecar `kernel/logs/solo-integration/r36-7-sweep.cmd.txt`. | done | `phase36 36.7:` |
| 36-rev | **Internal adversarial + fidelity review — REVISE.** `REVIEW-INTERNAL-PHASE36-2026-09-22.md` at repo root. Every ledgered evidence claim reproduces verbatim from the cited raw logs — zero fidelity defects (r36-1 kick chain :283-292; r36-2 3/3 `iter1_marker_chains=present_in_order`; r36-3 ir0 `…ffffffef` refusals + ir1 `IRTE authored` e1000 sid `0x10`→index 255/vec `0x98`, vblk sid `0x18`→index 254/vec `0x99`; r36-4 `cap@0x0x98` chain + `msix arm … readback=0x80018411` + `badges=0x0`; r36-5 authored/IsaCollision verdicts; r36-6 `frcd …0018` + `drain_at=603…detach_at=615`; r36-7 r36-k + R0_E1 needles). Findings: **1 major — M-36-1**: the parked sid-indexed attach IRTE is PRESENT + SVT=ALL/SQ=FULL to the device's own sid delivering vector 253 (`intel_vtd.rs:1211`, `intel_ir.rs:56`) for which the IDT installs NO gate (`idt.rs` covers 0-47/152-167/250-252/254) — a guest's own-sid remappable write to the PASSTHROUGH MSI-X table (36.4, P36-R3) hits present+verified → delivers 253 → #GP → `halt_loop` (`interrupts.rs:342-367`); components pre-date (DQ-25-8 parked design) but 36.4's msix-mc door is the first door arming the silicon-side engine — the trigger is phase-introduced. Disposition carried to a corrective lane: minimal dampening = `isr_253` EOI-only stub (253 deliberately unused by the IPI cluster); parked-present-vs-non-present ruling is the architect's. **2 minor**: m-36-1 dedupe check-then-act race in `interrupt_msi_bind` (`cap/space.rs:3381-3403` vs insert :3420-3441 — duplicate not rechecked inside the insert hold; bounded aliasing); m-36-2 MSI(0x05) authored pair unreachable — no door leg publishes authored addr/data into a real MSI cap (MSI-X works via the BAR table; e1000-MSI structurally unarmable) — carry to P37. **5 notes**: declares_msi kind-level (undeclared index still mints, bounded); the flagged 254 collision verified a namespace non-collision (IRTE index vs IDT vector — the genuine collision class is M-36-1's parked-253); pin-count labels stale by one (r36_4 ×7→8, r36_7 ×6→7 — suite totals honest); `authored_config_for` assumes probed 0x3C == post-override GSI (QEMU-true); `cap@0x0x98` pre-fix logs verbatim-as-committed (fixed 36.6). Suite honesty: re-measured **2303/0/19** (+19 doctests) at base — gate met exactly; fixture updates strengthened/tracked, never weakened; pins=0 added (no missing structural assertion warranted one). Diff hygiene: 50 commits all in-scope; sidecars complete. Close gate: HELD pending the M-36-1 corrective lane (or an architect boundary-carry ruling); sidecar `r36-review.cmd.txt`. | done — REVISE | `phase36 36-rev:` |
| 36.8 | **36-rev REVISE dispositions — M-36-1 ruling (a) + m-36-1 landed.** `arch/x86_64/idt.rs`: `isr_253` installed at vector 253 — the EOI-only gate (one-shot `PARKED_IRTE_DELIVERY_LOGGED` → `[IOMMU][VT-d] parked-irte delivery observed` journaled once per boot → LAPIC EOI → return; never panic, never halt, never `unhandled`) seated between the IPI cluster's 252/254 pair — stub (`isr_no_error!(isr_253, 253)`), install (`set(253, isr_253, 0)` inside `init()`), dispatch (`253 =>` arm). The parked sid-indexed attach IRTE (`PRESENT` + `SVT=ALL`/`SQ=FULL` bound to own sid, `IRTE_ATTACH_VECTOR = 0xFD` — `intel_ir.rs:56`, written `intel_vtd.rs:1211`) keeps DQ-25-8's semantics: delivery made inert-by-design, not absent. `cap/space.rs`: m-36-1 — the `(claim, table_index)` dedupe re-evaluated inside the second `BOUND_INTERRUPTS.lock()` hold, post-`msi_bind_route` and before the slot write (late hit unwinds `release_msi_route(&route)` + `msi_vector_free(vector)` + `Invalid` — the same verdict, no new surface). m-36-2 record-only — the MSI(`0x05`) authored pair is a dead letter (no door leg publishes it into a real MSI cap; e1000-MSI structurally unarmable) — verbatim in the sidecar + the named carry row appended. n-36-1..5 recorded verbatim in the sidecar; n-36-3's stale pin labels corrected in the ledger (`r36_4` ×7→8, `r36_7` ×6→7 — suite arithmetic already honest); n-36-1/n-36-2/n-36-4 record-only carries (no code); n-36-5 already fixed at 36.6. TCG leg — the ruling's scriptable trigger exists and was added: `pt_leg.rs` `msi_vblk_parked_probe` composes `index = own sid` (`sid = device_id>>8`, vblk `0x18` → `0xFEE00310`), binds `queue_msix_vector=1` through the virtio common-cfg window (vendor cap `0x09` cfg_type 1 — the write the authored arc never made), overwrites entry 1 through the claim IoMem window, and doorbells queue 0; `run-r36-4-vmmmsi.sh` pins `pt msi vblk parked probe` in the VMM chain and greps `parked-irte delivery observed` verbatim + counted (multi-journal = chain anomaly; absence = QEMU TCG's delivery truth). Host pins `r36_8` ×9 (8 structural — IDT-init gate + arm inertness + delivered-vector tie + insert-hold ordering + carry row + label fix + ledger placement + TCG-leg wiring — + the behavioral same-index dedupe pin). Gates: both `cargo check` legs clean; suite **2303→2312/0/19** (+19 doctests); `run-r36-4` ptvblk+ir1 verbatim — `marker_chains=present_in_order`, the parked leg end-to-end: `pt msi vblk parked probe sid=0x18 addr=0xfee00310` → `parked commoncfg bar=4 off=0x0 qsel=0x0 qmv=0x1` → `parked table[1] wrote addr=0xfee00310 … readback=0xfee00310` → `parked doorbell ok`; `parked_irte_delivery_count=0` (QEMU's vIOMMU doesn't deliver the remappable write — the emulated floor verbatim; `msix_mc_journal_count=1`, `irte_authored_count=2`, `p35_verdict=attach_ok`). Two riding fixes: `msix_table_map` idempotent against the authored leg's live table mapping (`parked map refused` otherwise); the DQ-34-6(i) interleave signature widened (`[^[]*\[` — a comma-adjacent `[SYSCALL]` splice broke a run with no retry). Sidecar `kernel/logs/solo-integration/r36-8-corrective.cmd.txt`. | done | `phase36 36.8:` |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase36: PLAN-PHASE36 draft` |
| ARCHITECT (rulings P36-R1..R6, amendments A-36-1/A-36-2/A-36-3, DQ-36-1..9 dispositions) | **RATIFIED** — P36-R1..R6 binding; A-36-1 (row 76 `SYS_VCPU_KICK` + exit class 16 `VCPU_RUN_EXIT_KICK` + kick-vector allocation) / A-36-2 (row 77 `SYS_INTERRUPT_MSI_BIND` lazy per-vector mint — exact verb name settled in its amendment text) / A-36-3 (INTx authoring, no row) adopted. DQ dispositions: DQ-36-1 **(a)** flag+resident-IPI; DQ-36-2 **(a)** new class 16; DQ-36-3 **(a)** door-side lazy mint on row 77 (claim-time mint stays rejected — windows never carry per-vector caps); DQ-36-4 **(a)** kernel-owned IRTE index band, top-down free list, `SVT=ALL`/`SQ=FULL` bound to real sid; DQ-36-5 **(a)** reserved IDT band above the IOAPIC ceiling, vector→binding dispatch, MSI `IRQ_ACK` = binding re-arm (edge semantics); DQ-36-6 **(a)** claim-span contract lands as 36.2 — the class struck three times, fix the placement contract before the mint surface grows; DQ-36-7 **(a)** attempt TCG kernel-observed MSI delivery — verbatim whatever QEMU yields, refusal floor committed regardless; DQ-36-8 **confirmed** — nothing gates on the AMD box (every guest-observing leg 36-K1 verbatim, run-ready); DQ-36-9 **(a)** m-35-1..3 land at 36.6. Row allocations: 76+77 consumed; 72 parked (A-30-1 named not consumed); 78–79 stay reserved. |
| RE-REVIEWER | **CLOSED** — 36-rev REVISE (0c/1M/2m/5n) discharged by corrective 36.8 (`a4102c3`): M-36-1 `isr_253` EOI-only gate installed (parked IRTE delivery inert-by-design; TCG parked-probe leg committed, `parked_irte_delivery_count=0` verbatim QEMU floor — 36-K2 carries delivery on real silicon); m-36-1 dedupe re-check inside the insert hold; m-36-2 MSI(0x05) dead-letter recorded + carried to P37; n-36-1..5 dispositioned. Suite 2327/0/19 at merge. **Phase 36 closes.** |
