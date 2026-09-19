# PLAN-PHASE28 — Phase-27 closure, BLK-CONF v1, and the Linux Driver Domain charter (R0.8 Track-E → LDD pivot)

**Base:** `hoplite/parion-f1e092d0` @ `89e16f0` + whatever Phase 27 lands
for 27.5/27-rev (this plan is drafted while 27.5 is in flight; the base
line is refreshed at phase entry — P28-R1).
**Track:** R0.8 Track-E closure + architecture record. First phase of
`PLAN-ROADMAP-PHASES-28-42.md`.

**Why now:** Phase 27 finishes the *native* proof of the claim model: a
production driver domain claims `0000:00:03.0`, serves `blk` over D3, and
`vfs` mounts through it. ARCH-DECISION-2 says that native driver is
scaffolding's *opposite* — the destination is native components, but the
**mechanism** for devices is Linux, so the project does not write drivers.
Nothing in the repo yet (a) states that rule in a form implementation
lanes can be held to, or (b) can *measure* "the same conformance suite"
that CRIT-DECAY (d) and INV-SYM depend on. Phase 28 supplies both, closes
the three open Phase-27 edges (27.2 disposition, 27.5 evidence, 27.6
bind/completion), and answers the one environment question every
hypervisor phase after it depends on: whether the TCG sandbox can run
SVM/NPT guests at all.

**What Phase 28 produces:** the ratified LDD charter
(`kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md`), the BLK-CONF v1
harness green against the native `blk` provider, the 27.6 bind →
notify → ack leg observed (or refused by name), the 27.2 re-disposition
on a current QEMU, the DQ-29-1 answer (SVM+NPT under TCG), and a closed
Phase-27 ledger.

Rulings are marked **PROPOSED** — planning lane; the architect ratifies.

## Normative inputs (binding)

- `kernel/docs/ARCH-DECISION-2.md` — INV-SYM, CRIT-DECAY, INV-POSIX.
- `docs/ring0/R0_8_DRIVER_DOMAINS.md` — §5 IRQ singleton rules, §7 VMM
  Ring-3 model (§7.1 loop, §7.3 SharedFrame disposition), §10 evidence
  classes, §11 deferrals.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — rows 32/36 (Interrupt
  bind/ack), 40–48 (`SYS_VIRTIO_*`), 50–59 (Vm family), 70 (claim); 71–79
  unallocated (Provisional block).
- `docs/ring0/R0_6_IOMMU_DESIGN.md` — §5.1 IR precondition, §5.2 G3
  bypass; `kernel/src/iommu/intel_ir.rs` `IR_TABLE_MAX_SID`.
- `shared/src/d3_contract.rs` (frozen wire), `shared/src/slot_layout.rs`
  (`DOMAIN_SERVICE_*` 96..99, additive-only).
- `PLAN-PHASE27.md` rulings P27-R1..R8 (carried) and its ledger/Carries.
- `PLAN-ROADMAP-PHASES-28-42.md` §0 (R-RM-1), Phase 28, DQ-RM-1..6.

## Rulings

| ID | Ruling (PROPOSED) |
|---|---|
| P28-R1 | Phase 28 starts only on a base where Phase 27's ledger is closed or every open 27.x row is explicitly carried here; 28.3 and 28.5 re-read the 27.5/27-rev outcome at entry rather than presuming it. |
| P28-R2 | P27-R1..R3 carried verbatim: contracts normative, `d3_contract.rs`/`slot_layout.rs` additive-only, no hardware claims, TCG proves the emulated path only. |
| P28-R3 | **No new native device code.** Phase 28 touches no driver datapath. `virtio_blk_driver` is exercised, not extended (R-LDD-1). |
| P28-R4 | BLK-CONF v1 is a *client* of the D3 wire as published — it observes the same `D3_OP_*` a `vfs` client would, adds no wire op, and never reads provider internals. It is the oracle Phase 33 must satisfy, so it is written against the contract, not against `virtio_blk_driver`'s behaviour; where the two disagree the contract wins and the driver divergence is a finding. |
| P28-R5 | Environment currency: the reference TCG environment from Phase 28 on is a locally built QEMU ≥ 9.x (DQ-RM-1) **if** 28.4 shows it reproduces the 27.1 chains; QEMU 6.2 results stay valid as historical evidence and are never re-run as new evidence. |
| P28-R6 | `IR_TABLE_MAX_SID` is not widened, and no IR-table shape changes, without an R0_6 amendment — even if 28.4 shows the IOAPIC bus-`0xff` scope is structural in QEMU. A structural finding becomes a *named* TCG gate in IOMMU_STATE, not a workaround. |
| P28-R7 | The ARCH-DECISION-3 text is authored by the planning lane and ratified by the architect; implementation lanes do not edit it. Its rulings R-LDD-1..9 bind Phases 29–42 once ratified. |

## Steps

| Step | Description | Doability | Depends on |
|---|---|---|---|
| 28.1 | **LDD charter.** `kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md` (drafted with this plan): R-LDD-1 no new native drivers + fixture reclassification, R-LDD-2 literal symmetry, R-LDD-3 stock Linux + `vbridge` only, R-LDD-4 trust class, R-LDD-5 INV-PT-1, R-LDD-6 apps live in Linux, R-LDD-7 executable CRIT-DECAY procedure, R-LDD-8 one LDD, R-LDD-9 evidence honesty; DQ-LDD-1..4 for the architect. Cross-references added to RING0_ROADMAP tail and ARCH-DECISION-2 (one "refined by" line — no body edit). | doc | — |
| 28.2 | **BLK-CONF v1.** New `conformance/blk/` crate (host) + a Ring-3 client ELF staged in the initramfs (TCG). Cases, each a named verdict row: `HELLO` handshake + version; `LOAD_RANGE` single-chunk, multi-chunk, maximum declared range, zero-length; chunk framing (48-byte payload, `DONE` terminal); `STORE_RANGE`/`STORE_CHUNK` then read-back equality; ERR taxonomy — `no-hello` (op before HELLO), `unknown-op`, `oversized-range`, `device-io` (provoked via a backing image truncated below the requested range); provider withdrawal/reconnect (`vfs`-style client re-`HELLO`). Host leg runs the cases against an in-process D3 loopback provider (contract model) so the harness is itself tested; TCG leg runs them against `virtio_blk_driver` on the 27.5 runner profile and pins the verdict table under `conformance/blk/expected/native-tcg.txt`. | H + T | 27.5 runner |
| 28.3 | **27.6 bind/completion leg** (if 27.5 did not land it; otherwise verification only). On the claim'd `0000:00:03.0` with verdict `Authored{n}`: `INTERRUPT_BIND` on the claim-minted Interrupt cap (singleton — row 32) → a `VIRTIO_BLK_T_IN` request → notification → `IRQ_ACK` (row 36) → completion consumed; marker chain `[VBLK] irq bind ok` → `[VBLK] irq notify` → `[VBLK] irq ack` pinned in the runner. Where the verdict is `Gated` (q35 GSI-11 collision, 27.6 ledger) the leg emits `[VBLK] VBLK_IRQ_GATED gate=isa-singleton` and the run is **PASS-by-refusal**, not a failure. | T | 27.6 |
| 28.4 | **Environment currency + 27.2 re-disposition (DQ-RM-1 / DQ-29-1).** (i) Build QEMU ≥ 9.x locally (`/home/ubuntu/qemu-new`, install recipe under `tools/qemu-local/README.md`); (ii) SVM/NPT-under-TCG probe: boot the payload `bzImage` with `-accel tcg -cpu max` and record `svm/npt/nrip_save` from `/proc/cpuinfo`, plus the kernel's `[HYP]` probe on TCG if the probe build runs without KVM; (iii) re-run `tools/run-r26-milestone-tcg.sh --intremap 1 --repeat 3` and `--intremap 0 --repeat 1` on the new QEMU → `kernel/logs/r28-4/`; grep `VBLK_ATTACH_GATED`, `sid=`, `HardwareTimeout`, `panic`; (iv) quote QEMU's `build_dmar` IOAPIC device-scope emission for the built tag. Disposition: **(a)** attach reachable → schedule 27.2's evidence-gather leg as 28.4b; **(b)** still gated → name the gate as structural-QEMU in IOMMU_STATE (P28-R6). DQ-29-1 answer recorded verbatim in the roadmap (T vs K for Phases 29–33). | T (env) | — |
| 28.4 (pre-run) | **Already executed by the planning lane** — evidence `kernel/logs/r28-dq/NOTES.md`: QEMU **9.2.0** built (`/home/ubuntu/qemu-new`); TCG `-cpu max` on **both** 6.2 and 9.2 advertises `svm`+`npt` but **no `nrip_save`** (no `vmx`/`ept`); the kernel's `[HYP]` probe on 9.2 TCG: `np=true nrips=false` → `svm.rs` refuses Linux VMRUN without NRIPS by ruling ("no TCG byte-advance fallback"). IR-on ×3 / IR-off ×1 on 9.2: `VBLK_ATTACH_GATED attach=never gate=s5.1-ir` in every run; 0 `HardwareTimeout`/panic/`[FATAL]`; DMAR IOAPIC scope `bus=0xff` confirmed **structural** in QEMU (`Q35_PSEUDO_BUS_PLATFORM`=0xff in `hw/i386/acpi-build.c` `build_dmar_q35`). **Disposition (b)** stands → 28.4b does not activate; P28-R6 applies. Finding for 28-rev: IR-on iteration 1 `marker_chains=BROKEN` (`irq notified@330` out of order; iterations 2–3 in order) — a possible ordering flake on 9.2, not a gate. **DQ-29-1 answer: Phases 29–33 runtime evidence is K-only** (nested KVM on the AMD box); TCG contributes model/unit tests on H and the non-hypervisor legs (IOMMU, claim, services). | T (done) | — |
| 28.4b | *(conditional — 28.4 outcome (a))* 27.2 evidence-gather + attach: PCI capability-chain walk filling `IommuAssignmentInput` {acs, sriov/ari/ats/pri/pasid, peer group}, `may_be_assigned` → `Allowed`, `SYS_DMA_ATTACH_DEVICE` on the claim'd handle, IRTE program + `attach_verdict`. Scope exactly as PLAN-PHASE27 27.2. | T | 28.4 (a) |
| 28.5 | **Phase-27 closure + roadmap tail.** 27.5 evidence rows and 27-rev dispositions confirmed in `PLAN-PHASE27.md`'s ledger (rows appended, none rewritten); RING0_ROADMAP status tail gains the Phase-27 row and the "Phase-28 direction" paragraph pointing at the roadmap and ARCH-DECISION-3; HYPERVISOR_STATE gains a one-paragraph "Ring-3 VMM track reopened — see Phases 29–30" note with the DQ-29-1 answer. | doc | 28.1–28.4 |
| 28-rev | Internal fidelity review: BLK-CONF verdict table vs D3 contract text (P28-R4); charter vs ARCH-DECISION-2 (no contradiction); evidence class of every 28.4 statement. | review | all |

Lane discipline as Phase 27: one commit per step, sidecar per step
under `kernel/logs/solo-integration/r28-*-*.cmd.txt`, ledger rows
appended at table end. Disjoint ownership: 28.1/28.5 docs only;
28.2 `conformance/` + initramfs staging in `tools/`; 28.3 driver crate +
runner markers; 28.4 `tools/qemu-local/` + `kernel/logs/r28-4/`, zero
source edits (28.4b is the only kernel-touching leg and is conditional).

## Carries — open deferrals + findings dispositioned

| Item | Source | Disposition here |
|---|---|---|
| 27.2 conditional attach under IR | P27 27.1 (b) `s5.1-ir` | re-dispositioned by 28.4 on a current QEMU; 28.4b if (a) |
| 27.6 bind/completion | P27 27.6 ledger ("deferred to 27.5") | 28.3 |
| MSI/MSI-X door, trigger/polarity, shared IRQ | R0_8 §11 | → Phase 36 (unchanged) |
| SharedFrame GPA-scoped model access | R0_8 §7.3 | → post-1.0 (roadmap 42.5) |
| Async VMM channel / exit deadline | R0_8 §7.1 item 4 | → Phase 36 `SYS_VCPU_KICK` |
| `Failed` hardware-reset path | R0_8 §11 | → Phase 37 |
| G-19-1 reclaim thread (R-20-1) | P19/P20 | → Phase 35 |
| G-19-2b EPT/NPT shootdown | P19 | → Phase 41 (Intel) / 37 (AMD) |
| F-22-12, F-22-1 | P22 | → Phase 39 |
| In-kernel Linux-smoke device models (RING0_SCOPE) | P7 legacy | frozen by ARCH-DECISION-3 §3; removed Phase 39 |
| **F-28-2** `init` agent_idx 4 (`vfs_server.elf`) frame slots start at 4500 > radix-12 root CNode → spawn fails (`conformance/blk/README.md`) | 28.2b pre-run | blocks the BLK-CONF TCG leg and any `vfs_server.elf` profile; fix is an init-lane change (re-band `FRAME_ALLOC_START + idx*1000`), scheduled as **28.2c** after the Phase-27 ledger closes |
| `vfs` write-through / `D3_VFS_WRITE` | P27 out-of-scope | stays amendment-class; DQ-RM-4 default = no |

## Design questions (provisional — evidence may revise)

- **DQ-28-1 BLK-CONF `device-io` provocation.** A truncated backing image
  is the only provider-agnostic way to force a device error on both the
  native and (later) LDD providers. Alternative: a fault-injection op —
  rejected (wire change). Default: truncated image, size pinned in the
  runner.
- **DQ-28-2 Harness location.** `conformance/blk/` as a workspace crate vs
  inside `tcg_driver/`. Default: new top-level `conformance/` — Phase 34
  adds `net/`, Phase 39 `fuzz/`.
- **DQ-28-3 QEMU tag.** 9.2.x (LTS-ish, matches the Phase-25 VT-d
  cross-check baseline) vs 10.x (matches the user's local build). Default:
  9.2; note any divergence from 10.x behaviour the user observes.
- **DQ-28-4 — ANSWERED by 28.4 (pre-run):** TCG has SVM+NPT but not
  nRIP-save, and the kernel refuses SVM guests without NRIPS (no
  byte-advance fallback — a standing ruling in `svm.rs`). Phases 29–33
  are therefore **K-only for runtime**; the roadmap's T columns for those
  phases collapse to "model/unit on H". No shadow paging and no
  instruction-length decoder is ever built to get around this.

## Out of scope

Any `vmm`/Linux/VMM code (Phase 29+); any new native driver (P28-R3);
`docs/ring0/` body edits other than the status-tail appends named in
28.5; `IR_TABLE_MAX_SID` or IR-table changes (P28-R6); real-hardware
steps; D3 wire changes; the 27.5 runner itself (owned by Phase 27 until
its ledger closes).

## Ledger

| Step | Description | Status | Commit |
|---|---|---|---|
| — | (plan draft — no implementation rows) | — | — |

## Sign-off

| Role | Sign-off |
|---|---|
| PLANNING lane (this draft) | `phase28: PLAN-PHASE28 draft + ARCH-DECISION-3 draft` |
| ARCHITECT (rulings + step acceptance) | — |
| RE-REVIEWER | — |
